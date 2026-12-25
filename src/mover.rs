use crate::{
    antigravity::Antigravity,
    core::{Binding, Identity, hc_json, inspect, valid_address},
    environment::{self, State},
    fabric::Installation,
    handoff::{self, Driver, Launch, Phase, Source},
    metrics::{Payload, Stage, Timing},
    queue::Queue,
    transcript,
    transport::{Remote, clean_path, digest},
    workspace,
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};

const RECEIPT: &[u8] = include_bytes!("../pi/receipt.ts");
const TICK: Duration = Duration::from_millis(500);

pub fn queue(id: &str) -> Result<Queue> {
    let dir =
        PathBuf::from(env::var_os("HOME").context("no home")?).join(".local/state/connectoid");
    Queue::new(&dir, id)
}

struct Copy {
    dir: PathBuf,
    cwd: PathBuf,
    first: Vec<u8>,
    fabric: Installation,
    manifest: String,
    transcript: PathBuf,
}

struct Move<'a> {
    session: Identity,
    agy: Antigravity,
    pane: String,
    born: u64,
    pid: u64,
    turn: Cell<Option<u64>>,
    file: PathBuf,
    parent: PathBuf,
    remote: Remote<'a>,
    build: &'a str,
    queue: Queue,
    timing: Timing,
    copied: Option<Copy>,
    started: RefCell<Option<String>>,
}

pub fn run(
    session: Identity,
    file: PathBuf,
    machine: &str,
    parent: PathBuf,
    machine_id: &str,
    build: &str,
) -> Result<Phase> {
    ensure!(
        environment::valid_machine(machine) && clean_path(&parent) && clean_path(&file),
        "invalid destination or session path"
    );
    let pane = session.pane.clone().context("not in a Core terminal")?;
    let q = queue(&session.id)?;
    let row = hc_json(&["get", &pane])?;
    let born = row["created_ms"]
        .as_u64()
        .context("missing Core creation time")?;
    let pid = match env::var("CONNECTOID_PI_PID") {
        Ok(pid) => pid.parse().context("invalid source PID")?,
        Err(_) => row["foreground"]["pid"]
            .as_u64()
            .context("missing foreground PID")?,
    };
    ensure!(pid > 0, "invalid source PID");
    let agy = Antigravity::from_env()?;
    let _owner = q.claim()?;
    let mut job = Move {
        session,
        agy,
        pane,
        born,
        pid,
        turn: Cell::new(None),
        file,
        parent,
        remote: Remote {
            machine,
            id: machine_id,
            transfers: Default::default(),
        },
        build,
        queue: q,
        timing: Timing::default(),
        copied: None,
        started: RefCell::default(),
    };
    let since = Instant::now();
    let result = (|| -> Result<Phase> {
        loop {
            if job.queue.phase()? == Some(Phase::Cancelled) {
                return Ok(Phase::Cancelled);
            }
            if let Some(_slot) = job.queue.try_slot()? {
                job.turn.set(None);
                let phase = handoff::attempt(&mut job)?;
                if phase != Phase::Queued {
                    return Ok(phase);
                }
            }
            ensure!(
                since.elapsed() < Duration::from_secs(3600),
                "queue expired without a ready session"
            );
            sleep(TICK);
        }
    })();
    let proposed = result.as_ref().copied().unwrap_or(Phase::Refused);
    let recorded = job.queue.enter(proposed);
    let result = if matches!(recorded, Ok(false)) {
        Ok(Phase::Cancelled)
    } else {
        result
    };
    let phase = result.as_ref().copied().unwrap_or(Phase::Refused);
    let transfers = job.remote.transfers.borrow();
    let outcome = job.timing.finish(since, phase, &transfers);
    if job.queue.record(&outcome).is_err() {
        eprintln!("Could not save local move metrics");
    }
    recorded?;
    result
}

impl Move<'_> {
    fn read_source(&self) -> Result<Source> {
        let list = hc_json(&["ls"])?;
        let t = hc_json(&["get", &self.pane])?;
        let status = inspect(self.session.clone(), Some(&list), Some(&t));
        if status.binding == Binding::Unavailable {
            return Ok(Source::Disconnected);
        }
        let label = t["labels"]["reflex.session"].as_str().unwrap_or_default();
        if status.binding != Binding::Labelled
            || (label != self.session.id && Path::new(label) != self.file)
            // Core kills the entire terminal, not just its foreground process.
            || t["reported"] != true
            || t["pid"] != self.pid
            || t["foreground"]["pid"] != self.pid
            || t["keep"] != false
            || t["rm"] != false
            || status.profile.is_some()
            || t["created_ms"] != self.born
            || t["status"]["app"] != "pi"
        {
            return Ok(Source::Changed);
        }
        if !status.machines.is_some_and(|rows| {
            rows.iter()
                .any(|m| m.name == self.remote.machine && m.state == "connected")
        }) {
            return Ok(Source::Disconnected);
        }
        let turn = t["turn"].as_u64().context("unknown Core turn")?;
        if !status.idle
            || self.turn.get().is_some_and(|old| old != turn)
            || shell_busy(&self.session.id)?
        {
            return Ok(Source::Busy);
        }
        self.turn.set(Some(turn));
        Ok(Source::Ready)
    }
    fn launch(&self, dir: &Path, cwd: &Path, file: &Path, local: bool) -> Result<String> {
        let label = format!("reflex.session={}", self.session.id);
        let mut cmd = Command::new("hc");
        cmd.args(["run", "--bg", "--json", "--no-parent", "--no-notify"]);
        let copy = self
            .copied
            .as_ref()
            .context("missing verified environment")?;
        if !local {
            self.remote.verify_host()?;
            cmd.args(["--on", self.remote.id]);
        }
        cmd.arg("--cwd")
            .arg(cwd)
            .args(["--label", &label, "--label", "reflex.kind=pi", "--"]);
        if !local && self.agy.required() {
            cmd.args(["env", "AGY_ENGINE=acp"]);
        }
        let result = cmd
            .args(["pi", "--session"])
            .arg(file)
            .arg("-e")
            .arg(copy.fabric.entry(local))
            .arg("-e")
            .arg(dir.join("receipt.ts"))
            .output()?;
        ensure!(result.status.success(), "unconfirmed Core launch");
        let json: Value = serde_json::from_slice(&result.stdout)?;
        let address = json["address"].as_str().context("missing address")?;
        if local {
            ensure!(
                valid_address(address) && address != self.pane,
                "wrong source pane"
            );
        } else {
            ensure!(
                address
                    .strip_prefix(&format!("{}/", self.remote.machine))
                    .is_some_and(valid_address),
                "wrong destination pane"
            );
        }
        Ok(address.into())
    }
    fn observe(&self, address: &str, dir: &Path, cwd: &Path, file: &Path, local: bool) -> Launch {
        let receipt = dir.join("started.json");
        for _ in 0..40 {
            if let Ok(t) = hc_json(&["get", address])
                && t["address"] == address
                && t["labels"]["reflex.session"] == self.session.id
            {
                if t["state"] == "finished" {
                    if !local {
                        self.timing.resume.set(Some(Launch::Refused));
                    }
                    return Launch::Refused;
                }
                if t["state"] == "live"
                    && t["reported"] == true
                    && t["status"]["app"] == "pi"
                    && matches!(
                        t["status"]["state"].as_str(),
                        Some("idle" | "done" | "finished")
                    )
                    && self.matches_workspace(local, cwd, &t["foreground"]["cwd"])
                {
                    let raw = if local {
                        fs::read_to_string(&receipt).ok()
                    } else {
                        self.remote
                            .exec(r#"cat -- "$1""#, &[receipt.to_str().unwrap()], &[])
                            .ok()
                    };
                    if let Some(r) = raw.and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        && r["id"] == self.session.id
                        && r["file"].as_str() == file.to_str()
                        && r["pane"].as_str() == address.rsplit('/').next()
                        && self.matches_workspace(local, cwd, &r["cwd"])
                        && self.matches_workspace(local, cwd, &r["workspace"])
                        && (local || self.agy.accepts_resume(&r))
                        && self
                            .copied
                            .as_ref()
                            .is_some_and(|c| c.fabric.accepts(&r, local))
                    {
                        if !local {
                            self.timing.workspace_match.set(Some(true));
                            self.timing.resume.set(Some(Launch::Verified));
                        }
                        return Launch::Verified;
                    }
                }
            }
            sleep(TICK);
        }
        Launch::Unknown
    }
    fn matches_workspace(&self, local: bool, expected: &Path, observed: &Value) -> bool {
        let matches = observed.as_str() == expected.to_str();
        if !local && !matches && observed.is_string() {
            self.timing.workspace_match.set(Some(false));
        }
        matches
    }

    fn stage_files(&mut self) -> Result<()> {
        let inspection = environment::preflight(self.remote.machine, self.agy.required())?;
        let report = inspection.report;
        ensure!(
            matches!(report.state, State::Ready | State::UpdateNeeded),
            "destination not ready: {:?}",
            report.state
        );
        ensure!(
            report.machine_id.as_deref() == Some(self.remote.id) && inspection.build == self.build,
            "machine or build changed after confirmation"
        );
        let fabric = inspection
            .installation
            .context("missing Fabric installation")?;
        self.agy.check_cli(&self.remote)?;
        let from = Path::new(&self.session.cwd);
        let project = workspace::git_toplevel(from)?;
        let temp = tempfile::tempdir()?;
        ensure!(
            !self.file.canonicalize()?.starts_with(&project),
            "session store inside project"
        );
        let staged = workspace::stage(from, &temp.path().join("project"))?;
        let dir = self.remote.allocate(&self.parent)?;
        let root = dir.join("project");
        let relative = staged.cwd.strip_prefix(&staged.root)?;
        let cwd = if relative.as_os_str().is_empty() {
            root.clone()
        } else {
            root.join(relative)
        };
        let first = transcript::mapped(&self.file, &self.session.id, from, &cwd, false)?;
        ensure!(self.queue.phase()? == Some(Phase::Copying), "cancelled");
        let manifest = self.remote.project(&staged.root, &root, &staged.manifest)?;
        ensure!(self.queue.phase()? == Some(Phase::Copying), "cancelled");
        self.remote.upload(
            Payload::Receipt,
            &dir.join("receipt.ts"),
            RECEIPT,
            &digest(RECEIPT),
        )?;
        self.remote.upload(
            Payload::InitialTranscript,
            &dir.join("initial.part"),
            &first[..],
            &digest(&first),
        )?;
        ensure!(
            workspace::build_manifest(&project)? == staged.manifest,
            "source changed during copy"
        );
        self.remote.recheck(&root, &manifest, &cwd)?;
        self.remote
            .check(&dir.join("receipt.ts"), &digest(RECEIPT))?;
        self.timing.last.set(Stage::FilesVerified);
        fabric.prepare(&self.remote, &dir, &cwd, &self.agy, || {
            ensure!(self.queue.phase()? == Some(Phase::Copying), "cancelled");
            Ok(())
        })?;
        self.remote.recheck(&root, &manifest, &cwd)?;
        ensure!(
            workspace::build_manifest(&project)? == staged.manifest,
            "source changed during runtime check"
        );
        self.copied = Some(Copy {
            fabric,
            transcript: transcript::session_dir(&dir, &cwd)?
                .join(format!("move_{}.jsonl", self.session.id)),
            manifest,
            dir,
            cwd,
            first,
        });
        self.timing.last.set(Stage::SetupVerified);
        Ok(())
    }
}

impl Driver for Move<'_> {
    fn enter(&self, phase: Phase) -> Result<bool> {
        self.queue.enter(phase)
    }
    fn source(&self) -> Source {
        self.read_source().unwrap_or(Source::Disconnected)
    }
    fn stage(&mut self) -> Result<()> {
        let start = Instant::now();
        self.timing.attempts += 1;
        let result = self.stage_files();
        self.timing.staging += start.elapsed();
        result
    }
    fn close_and_confirm(&self) -> Result<()> {
        self.timing.closing.set(Some(Instant::now()));
        ensure!(
            self.read_source()? == Source::Ready,
            "source changed before close"
        );
        self.remote.verify_host()?;
        let result = Command::new("hc")
            .args(["kill", &self.pane, "--json"])
            .output()?;
        ensure!(result.status.success(), "close refused");
        for _ in 0..20 {
            let t = hc_json(&["get", &self.pane])?;
            if t["address"] == self.pane && t["state"] == "finished" && t["created_ms"] == self.born
            {
                self.timing.closed.set(Some(Instant::now()));
                self.timing.last.set(Stage::SourceClosed);
                return Ok(());
            }
            sleep(TICK);
        }
        anyhow::bail!("close not confirmed")
    }
    fn refresh(&mut self) -> Result<()> {
        let c = self.copied.as_ref().context("missing copy")?;
        let data = transcript::mapped(
            &self.file,
            &self.session.id,
            Path::new(&self.session.cwd),
            &c.cwd,
            true,
        )?;
        ensure!(data.starts_with(&c.first), "session changed before resume");
        self.remote.upload(
            Payload::FinalTranscript,
            &c.transcript,
            &data[..],
            &digest(&data),
        )?;
        self.remote
            .recheck(&c.dir.join("project"), &c.manifest, &c.cwd)?;
        self.remote
            .check(&c.dir.join("receipt.ts"), &digest(RECEIPT))?;
        c.fabric.verify(&self.remote)?;
        self.remote.check(&c.transcript, &digest(&data))?;
        self.timing.last.set(Stage::TranscriptVerified);
        Ok(())
    }
    fn start(&self) -> Launch {
        self.timing.resume.set(Some(Launch::Unknown));
        let Some(c) = &self.copied else {
            return Launch::Refused;
        };
        let Ok(pane) = self.launch(&c.dir, &c.cwd, &c.transcript, false) else {
            return Launch::Unknown;
        };
        self.started.replace(Some(pane.clone()));
        self.observe(&pane, &c.dir, &c.cwd, &c.transcript, false)
    }
    fn reconcile(&self) -> Launch {
        let Some(c) = &self.copied else {
            return Launch::Unknown;
        };
        let pane = if let Some(pane) = self.started.borrow().clone() {
            pane
        } else {
            // A lost run response does not mean dispatch failed. Only the new Pi
            // can supply its pane via this copy's private receipt.
            let path = c.dir.join("started.json");
            let Ok(raw) = self
                .remote
                .exec(r#"cat -- "$1""#, &[path.to_str().unwrap()], &[])
            else {
                return Launch::Unknown;
            };
            let Ok(receipt) = serde_json::from_str::<Value>(&raw) else {
                return Launch::Unknown;
            };
            let Some(id) = receipt["pane"].as_str().filter(|p| valid_address(p)) else {
                return Launch::Unknown;
            };
            if receipt["id"] != self.session.id || receipt["file"].as_str() != c.transcript.to_str()
            {
                return Launch::Unknown;
            }
            format!("{}/{id}", self.remote.machine)
        };
        self.observe(&pane, &c.dir, &c.cwd, &c.transcript, false)
    }
    fn reopen_source(&self) -> Launch {
        let Ok(dir) = tempfile::tempdir() else {
            return Launch::Unknown;
        };
        let cwd = Path::new(&self.session.cwd);
        if fs::write(dir.path().join("receipt.ts"), RECEIPT).is_err() {
            return Launch::Unknown;
        }
        let Ok(pane) = self.launch(dir.path(), cwd, &self.file, true) else {
            return Launch::Unknown;
        };
        self.observe(&pane, dir.path(), cwd, &self.file, true)
    }
}

fn shell_busy(id: &str) -> Result<bool> {
    let home = PathBuf::from(env::var_os("HOME").context("no home")?);
    let path = env::var_os("PI_CODING_AGENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".pi/agent"))
        .join("reflex/sessions");
    if !path.try_exists()? {
        return Ok(false);
    }
    for entry in fs::read_dir(path)? {
        let file = entry?.path();
        if file.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let row: Value = serde_json::from_slice(&fs::read(&file)?)?;
        if row["sessionId"] == id
            && row["pid"]
                .as_u64()
                .is_some_and(|pid| Path::new("/proc").join(pid.to_string()).exists())
            && (row["status"] == "shell"
                || (row["status"] == "busy"
                    && row["parkedJobId"].as_str().unwrap_or_default().is_empty()))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
