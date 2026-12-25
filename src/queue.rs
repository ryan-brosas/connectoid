use crate::handoff::Phase;
use anyhow::{Result, ensure};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

fn lock_file(path: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?)
}

pub struct Queue {
    dir: PathBuf,
    key: String,
}

impl Queue {
    pub fn new(dir: &Path, id: &str) -> Result<Self> {
        ensure!(
            !id.is_empty()
                && id.len() <= 128
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "invalid Pi ID"
        );
        Ok(Self {
            dir: dir.to_owned(),
            key: id.into(),
        })
    }
    fn file(&self, ext: &str) -> PathBuf {
        self.dir.join(format!("{}.{ext}", self.key))
    }
    pub(crate) fn record(&self, outcome: &crate::metrics::Outcome<'_>) -> Result<()> {
        let mut tmp = tempfile::Builder::new()
            .prefix("outcome.")
            .tempfile_in(&self.dir)?;
        serde_json::to_writer(&mut tmp, outcome)?;
        let dest = tmp.path().with_added_extension("json");
        tmp.persist_noclobber(dest)?;
        Ok(())
    }
    pub fn phase(&self) -> Result<Option<Phase>> {
        match fs::read(self.file("json")) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn write(&self, phase: Phase) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(&self.dir)?;
        tmp.write_all(&serde_json::to_vec(&phase)?)?;
        tmp.persist(self.file("json"))?;
        Ok(())
    }
    fn guard(&self) -> Result<File> {
        let lock = lock_file(&self.file("lock"))?;
        lock.lock()?;
        Ok(lock)
    }
    pub fn claim(&self) -> Result<File> {
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&self.dir)?;
        let owner = lock_file(&self.file("owner"))?;
        owner.try_lock()?;
        let _guard = self.guard()?;
        ensure!(
            !matches!(
                self.phase()?,
                Some(
                    Phase::Closing
                        | Phase::Starting
                        | Phase::Checking
                        | Phase::Recovering
                        | Phase::RecoveryNeeded
                        | Phase::CloseUnconfirmed
                        | Phase::DestinationReady
                )
            ),
            "prior handoff requires inspection"
        );
        self.write(Phase::Queued)?;
        Ok(owner)
    }
    pub fn try_slot(&self) -> Result<Option<File>> {
        let lock = lock_file(&self.dir.join("active.lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(lock)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    pub fn enter(&self, next: Phase) -> Result<bool> {
        let _guard = self.guard()?;
        if self.phase()? == Some(Phase::Cancelled) {
            return Ok(false);
        }
        self.write(next)?;
        Ok(true)
    }
    pub fn cancel(&self) -> Result<()> {
        let _guard = self.guard()?;
        ensure!(
            self.phase()?.is_some_and(Phase::cancellable),
            "no cancellable move"
        );
        self.write(Phase::Cancelled)
    }
}
