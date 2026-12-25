use anyhow::{Result, ensure};
use connectoid::handoff::{Driver, Launch, Phase, Source, attempt};
use std::cell::RefCell;

struct Move {
    snapshots: RefCell<Vec<Source>>,
    log: RefCell<Vec<&'static str>>,
    cancel_at: Option<Phase>,
    fail: Option<&'static str>,
    start: Launch,
    late: Launch,
    recovery: Launch,
}
impl Default for Move {
    fn default() -> Self {
        Self {
            snapshots: RefCell::default(),
            log: RefCell::default(),
            cancel_at: None,
            fail: None,
            start: Launch::Verified,
            late: Launch::Unknown,
            recovery: Launch::Verified,
        }
    }
}
impl Move {
    fn run(&mut self, outcome: Phase, calls: &[&str]) {
        self.log.borrow_mut().clear();
        assert_eq!(attempt(self).unwrap(), outcome);
        assert_eq!(*self.log.borrow(), calls);
    }
    fn call(&self, label: &'static str) -> Result<()> {
        self.log.borrow_mut().push(label);
        ensure!(self.fail != Some(label), "failed {label}");
        Ok(())
    }
}
impl Driver for Move {
    fn source(&self) -> Source {
        self.snapshots.borrow_mut().pop().unwrap_or(Source::Ready)
    }
    fn enter(&self, p: Phase) -> Result<bool> {
        Ok(self.cancel_at != Some(p))
    }
    fn stage(&mut self) -> Result<()> {
        self.call("copy")
    }
    fn close_and_confirm(&self) -> Result<()> {
        self.call("close")
    }
    fn refresh(&mut self) -> Result<()> {
        self.call("tail")
    }
    fn start(&self) -> Launch {
        self.call("start").unwrap();
        self.start
    }
    fn reconcile(&self) -> Launch {
        self.call("check").unwrap();
        self.late
    }
    fn reopen_source(&self) -> Launch {
        self.call("reopen").unwrap();
        self.recovery
    }
}

#[test]
fn busy_disconnect_and_new_turn_requeue_before_close() {
    use Source::*;
    let mut m = Move::default();
    for state in [Busy, Disconnected] {
        m.snapshots.borrow_mut().push(state);
        m.run(Phase::Queued, &[]);
        m.snapshots.borrow_mut().extend([state, Ready]);
        m.run(Phase::Queued, &["copy"]);
    }
    m.snapshots.borrow_mut().extend([Changed, Ready]);
    m.run(Phase::Refused, &["copy"]);
    m.run(Phase::DestinationReady, &["copy", "close", "tail", "start"]);
}
#[test]
fn cancel_or_copy_failure_never_closes() {
    let mut m = Move {
        cancel_at: Some(Phase::Queued),
        ..Default::default()
    };
    m.run(Phase::Cancelled, &[]);
    m.cancel_at = Some(Phase::Closing);
    m.run(Phase::Cancelled, &["copy"]);
    m.fail = Some("copy");
    m.cancel_at = None;
    m.log.borrow_mut().clear();
    assert!(attempt(&mut m).is_err());
    assert_eq!(*m.log.borrow(), ["copy"]);
    assert!(Phase::Copying.cancellable());
    assert!(!Phase::Closing.cancellable());
}
#[test]
fn interrupted_setup_requeues_only_while_disconnected_or_busy() {
    for interrupted in [Source::Disconnected, Source::Busy] {
        let mut m = Move {
            fail: Some("copy"),
            ..Default::default()
        };
        m.snapshots
            .borrow_mut()
            .extend([interrupted, Source::Ready]);
        m.run(Phase::Queued, &["copy"]);
        m.fail = None;
        m.run(Phase::DestinationReady, &["copy", "close", "tail", "start"]);
    }
}

#[test]
fn close_refusal_stops_and_confirmed_failures_recover() {
    let mut m = Move {
        fail: Some("close"),
        ..Default::default()
    };
    m.run(Phase::CloseUnconfirmed, &["copy", "close"]);
    m.fail = Some("tail");
    m.run(Phase::Recovered, &["copy", "close", "tail", "reopen"]);
    m.fail = None;
    m.start = Launch::Refused;
    m.run(
        Phase::Recovered,
        &["copy", "close", "tail", "start", "reopen"],
    );
    m.recovery = Launch::Unknown;
    m.run(
        Phase::RecoveryNeeded,
        &["copy", "close", "tail", "start", "reopen"],
    );
}
#[test]
fn lost_receipt_never_creates_a_second_writer() {
    let mut m = Move {
        start: Launch::Unknown,
        ..Default::default()
    };
    m.run(
        Phase::RecoveryNeeded,
        &["copy", "close", "tail", "start", "check"],
    );
    m.late = Launch::Verified;
    m.run(
        Phase::DestinationReady,
        &["copy", "close", "tail", "start", "check"],
    );
}
