use anyhow::Result;
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Source {
    Ready,
    Busy,
    Disconnected,
    Changed,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Launch {
    Verified,
    Refused,
    Unknown,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Queued,
    Copying,
    Closing,
    Starting,
    Checking,
    Recovering,
    Cancelled,
    Refused,
    CloseUnconfirmed,
    Recovered,
    RecoveryNeeded,
    DestinationReady,
}

impl Phase {
    pub fn cancellable(self) -> bool {
        matches!(self, Self::Queued | Self::Copying)
    }
}

pub trait Driver {
    fn source(&self) -> Source;
    /// Check cancellation and publish the phase under the same lock.
    fn enter(&self, phase: Phase) -> Result<bool>;
    fn stage(&mut self) -> Result<()>;
    fn close_and_confirm(&self) -> Result<()>;
    fn refresh(&mut self) -> Result<()>;
    fn start(&self) -> Launch;
    fn reconcile(&self) -> Launch;
    fn reopen_source(&self) -> Launch;
}

/// Caller owns one move slot. A queued result releases it until the next Core snapshot.
pub fn attempt(driver: &mut impl Driver) -> Result<Phase> {
    use Phase::*;
    if !driver.enter(Queued)? {
        return Ok(Cancelled);
    }
    match driver.source() {
        Source::Ready => (),
        Source::Changed => return Ok(Refused),
        _ => return Ok(Queued),
    }
    if !driver.enter(Copying)? {
        return Ok(Cancelled);
    }
    driver.stage()?;
    match driver.source() {
        Source::Ready => (),
        Source::Changed => return Ok(Refused),
        _ => {
            return Ok(if driver.enter(Queued)? {
                Queued
            } else {
                Cancelled
            });
        }
    }
    if !driver.enter(Closing)? {
        return Ok(Cancelled);
    }
    if driver.close_and_confirm().is_err() {
        return Ok(CloseUnconfirmed);
    }
    // Once closed, a status write failure must not skip recovery.
    let launch = if driver.refresh().is_err() {
        Launch::Refused
    } else {
        let _ = driver.enter(Starting);
        driver.start()
    };
    let result = if launch == Launch::Unknown {
        let _ = driver.enter(Checking);
        driver.reconcile()
    } else {
        launch
    };
    Ok(match result {
        Launch::Verified => DestinationReady,
        Launch::Unknown => RecoveryNeeded,
        Launch::Refused => {
            let _ = driver.enter(Recovering);
            if driver.reopen_source() == Launch::Verified {
                Recovered
            } else {
                RecoveryNeeded
            }
        }
    })
}
