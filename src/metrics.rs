use crate::handoff::{Launch, Phase};
use serde::Serialize;
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Payload {
    Project,
    Manifest,
    Receipt,
    InitialTranscript,
    FinalTranscript,
    Fabric,
}

#[derive(Serialize)]
pub(crate) struct Transfer {
    pub kind: Payload,
    pub bytes: u64,
    pub elapsed_ms: u128,
    pub verified: bool,
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    #[default]
    Queued,
    FilesVerified,
    SetupVerified,
    SourceClosed,
    TranscriptVerified,
    Resumed,
}

#[derive(Default)]
pub(crate) struct Timing {
    pub staging: Duration,
    pub attempts: u32,
    pub last: Cell<Stage>,
    pub closing: Cell<Option<Instant>>,
    pub closed: Cell<Option<Instant>>,
    pub workspace_match: Cell<Option<bool>>,
    pub resume: Cell<Option<Launch>>,
}

#[derive(Serialize)]
pub(crate) struct Outcome<'a> {
    last_completed: Stage,
    outcome: Phase,
    elapsed_ms: u128,
    queue_ms: u128,
    staging_ms: u128,
    close_to_ready_ms: Option<u128>,
    retries: u32,
    workspace_match: Option<bool>,
    resume: Option<Launch>,
    model_override: Option<bool>,
    transfers: &'a [Transfer],
}

impl Timing {
    pub fn finish<'a>(
        &self,
        since: Instant,
        outcome: Phase,
        transfers: &'a [Transfer],
    ) -> Outcome<'a> {
        let now = Instant::now();
        let ready = outcome == Phase::DestinationReady;
        let before_close = self.closing.get().unwrap_or(now).duration_since(since);
        Outcome {
            last_completed: if ready {
                Stage::Resumed
            } else {
                self.last.get()
            },
            outcome,
            elapsed_ms: now.duration_since(since).as_millis(),
            queue_ms: before_close.saturating_sub(self.staging).as_millis(),
            staging_ms: self.staging.as_millis(),
            close_to_ready_ms: self
                .closed
                .get()
                .filter(|_| ready)
                .map(|t| now.duration_since(t).as_millis()),
            retries: self.attempts.saturating_sub(1),
            workspace_match: self.workspace_match.get(),
            resume: self.resume.get(),
            model_override: None,
            transfers,
        }
    }
}
