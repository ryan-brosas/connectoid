//! Read-only readiness probe for a Herdr Core host.
//!
//! `probe` checks Core, Pi and the bootstrap. `preflight` also fingerprints
//! the runtime tree. Neither installs anything or opens a Pi session. Only
//! a confirmed move exercises the selected package in a fresh Pi process.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, process::Command};

/// The fixed remote check. It prints `pi=`, `fabric=` and `agy=` lines and
/// nothing else. It carries no host name and no caller-supplied value.
pub const STATIC_CHECK: &str = r#"PATH="$HOME/.local/bin:$PATH"
export PATH
pi=
if command -v pi >/dev/null 2>&1; then
  pi=$(pi --version 2>/dev/null | head -n 1 | tr -d '\r')
fi
root=${PI_FABRIC_ROOT:-$HOME/.pi/agent/npm/node_modules/pi-fabric}
fabric=
f="$root/dist/extension-bootstrap.js"
if [ -f "$f" ]; then
  if command -v sha256sum >/dev/null 2>&1; then
    fabric=$(sha256sum -- "$f" 2>/dev/null | cut -d' ' -f1)
  elif command -v shasum >/dev/null 2>&1; then
    fabric=$(shasum -a 256 -- "$f" 2>/dev/null | cut -d' ' -f1)
  fi
fi
agy=0
if command -v "${AGY_BIN:-agy}" >/dev/null 2>&1; then
  agy=1
fi
printf 'pi=%s\nfabric=%s\nagy=%s\n' "$pi" "$fabric" "$agy""#;

/// What the destination must have installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirements {
    /// The Pi version Pi must report on the host, e.g. `1.11.0`.
    pub pi: String,
    /// The sha256 of `dist/extension-bootstrap.js` in the Fabric build the
    /// host must have installed.
    pub fabric_sha256: String,
    /// Whether the host must also provide the `agy` CLI for Antigravity.
    pub antigravity: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// All static checks passed. No code from the package has run yet.
    #[serde(rename = "disk_match")]
    Ready,
    Disconnected,
    MissingPi,
    MissingFabric,
    UpdateNeeded,
    MissingAgy,
    PiMismatch,
}

/// The result of one probe. Missing parts are resolved before version
/// mismatches: `MissingPi`, then `MissingFabric`, then `MissingAgy`, then
/// `PiMismatch`, then `UpdateNeeded`, then `Ready`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Readiness {
    pub machine: String,
    /// The id from the exact connected `machine ls` row. `None` when the host
    /// is not connected.
    pub machine_id: Option<String>,
    pub state: State,
    /// The version the host reported, when `pi` ran there.
    pub installed_pi: Option<String>,
    /// The digest of the installed `dist/extension-bootstrap.js`. This is the
    /// file on disk, not a record of the build Pi loaded.
    pub installed_fabric_sha256: Option<String>,
    /// Whether `agy` is on the host's path. Presence, not sign-in or
    /// `agy acp`.
    pub agy: bool,
    /// A fixed reason phrase, never remote output or a path.
    pub detail: Option<String>,
}

/// The output of one `hc` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completed {
    pub success: bool,
    pub stdout: Vec<u8>,
}

pub trait Runner {
    fn hc(&self, args: &[&str]) -> Result<Completed>;
}

/// Runs the real `hc` binary.
pub struct Hc;

impl Runner for Hc {
    fn hc(&self, args: &[&str]) -> Result<Completed> {
        let out = Command::new("hc")
            .args(args)
            .env_remove("REFLEX_TOKEN")
            .output()
            .context("cannot run hc")?;
        Ok(Completed {
            success: out.status.success(),
            stdout: out.stdout,
        })
    }
}

/// Probe `machine` through the real `hc`.
pub fn probe(machine: &str, requirements: &Requirements) -> Result<Readiness> {
    probe_with(&Hc, machine, requirements)
}

/// Probe `machine` through `runner`. A bad machine name is rejected before
/// any `hc` call. A host that is not connected is reported without an exec.
pub fn probe_with(
    runner: &dyn Runner,
    machine: &str,
    requirements: &Requirements,
) -> Result<Readiness> {
    if !valid_machine(machine) {
        bail!("invalid machine name");
    }
    let listed = runner.hc(&["machine", "ls", "--json"])?;
    ensure!(listed.success, "hc machine ls failed");
    let Some(id) = connected_id(&listed.stdout, machine)? else {
        return Ok(Readiness {
            machine: machine.to_owned(),
            machine_id: None,
            state: State::Disconnected,
            installed_pi: None,
            installed_fabric_sha256: None,
            agy: false,
            detail: Some("host is not connected".to_owned()),
        });
    };
    let remote = runner.hc(&[
        "exec",
        "--on",
        &id,
        "--timeout",
        "15",
        "--",
        "sh",
        "-c",
        STATIC_CHECK,
    ])?;
    ensure!(remote.success, "hc exec failed");
    let facts = parse(&remote.stdout)?;
    Ok(evaluate(machine, &id, requirements, facts))
}

/// Read the exact connected row's id from `hc machine ls --json`.
pub fn machine_id(machine: &str) -> Result<Option<String>> {
    if !valid_machine(machine) {
        bail!("invalid machine name");
    }
    let listed = Hc.hc(&["machine", "ls", "--json"])?;
    ensure!(listed.success, "hc machine ls failed");
    connected_id(&listed.stdout, machine)
}

#[derive(Serialize)]
pub struct Inspection {
    #[serde(flatten)]
    pub report: Readiness,
    pub build: String,
    #[serde(skip)]
    pub(crate) installation: Option<crate::fabric::Installation>,
}

/// Inspection never starts the destination Pi or installs files. Even a disk
/// match still needs the in-process exercise before closing the source.
pub fn preflight(machine: &str, antigravity: bool) -> Result<Inspection> {
    let build = crate::fabric::Build::local()?;
    let pi = Command::new("pi").arg("--version").output()?;
    ensure!(pi.status.success(), "cannot read Pi version");
    let needs = Requirements {
        pi: String::from_utf8(pi.stdout)?.trim().into(),
        fabric_sha256: build.entry.clone(),
        antigravity,
    };
    let mut report = probe(machine, &needs)?;
    let id = build.id.clone();
    let installation = if matches!(report.state, State::Ready | State::UpdateNeeded) {
        let remote = crate::transport::Remote {
            machine,
            transfers: Default::default(),
            id: report
                .machine_id
                .as_deref()
                .context("missing machine identity")?,
        };
        let installation = build.locate(&remote)?;
        (report.state, report.detail) = if installation.current {
            (
                State::Ready,
                Some("disk match only; runtime not tested".into()),
            )
        } else {
            (
                State::UpdateNeeded,
                Some("Fabric runtime files differ".into()),
            )
        };
        Some(installation)
    } else {
        None
    };
    Ok(Inspection {
        report,
        build: id,
        installation,
    })
}

pub fn valid_machine(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[derive(Deserialize)]
struct Row {
    name: String,
    state: String,
    #[serde(default)]
    id: Option<String>,
}

fn connected_id(stdout: &[u8], machine: &str) -> Result<Option<String>> {
    let listing: Value =
        serde_json::from_slice(stdout).context("hc machine ls returned invalid JSON")?;
    let rows: Vec<Row> = serde_json::from_value(listing["machines"].clone())
        .context("hc machine ls returned an unexpected machine list")?;
    let mut matching = rows.iter().filter(|row| row.name == machine);
    let Some(row) = matching.next() else {
        return Ok(None);
    };
    ensure!(
        matching.next().is_none(),
        "hc machine ls listed the machine more than once"
    );
    if row.state != "connected" {
        return Ok(None);
    }
    let id = row
        .id
        .as_deref()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| anyhow::anyhow!("connected machine has no id"))?;
    ensure!(valid_machine(id), "connected machine has an invalid id");
    Ok(Some(id.to_owned()))
}

struct Facts {
    pi: Option<String>,
    fabric_sha256: Option<String>,
    agy: bool,
}

fn parse(stdout: &[u8]) -> Result<Facts> {
    let text = std::str::from_utf8(stdout).context("remote check printed invalid UTF-8")?;
    let mut values = BTreeMap::new();
    for line in text.lines() {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| anyhow::anyhow!("remote check printed a malformed line"))?;
        ensure!(
            !value.chars().any(char::is_control),
            "remote check printed a malformed line"
        );
        ensure!(
            values.insert(key, value).is_none(),
            "remote check printed a repeated key"
        );
    }
    ensure!(
        values.len() == 3
            && ["pi", "fabric", "agy"]
                .iter()
                .all(|k| values.contains_key(k)),
        "remote check printed an unexpected set of keys"
    );
    let pi = values["pi"].to_owned();
    let fabric = values["fabric"].to_owned();
    let agy = values["agy"].to_owned();
    ensure!(
        fabric.is_empty() || valid_sha256(&fabric),
        "remote check printed an invalid Fabric digest"
    );
    ensure!(
        matches!(agy.as_str(), "0" | "1"),
        "remote check printed an invalid agy value"
    );
    Ok(Facts {
        pi: Some(pi).filter(|v| !v.is_empty()),
        fabric_sha256: Some(fabric).filter(|v| !v.is_empty()),
        agy: agy == "1",
    })
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn evaluate(
    machine: &str,
    machine_id: &str,
    requirements: &Requirements,
    facts: Facts,
) -> Readiness {
    let (state, detail) = if facts.pi.is_none() {
        (State::MissingPi, Some("pi is not installed"))
    } else if facts.fabric_sha256.is_none() {
        (
            State::MissingFabric,
            Some("the pi-fabric extension bootstrap is not installed"),
        )
    } else if requirements.antigravity && !facts.agy {
        (State::MissingAgy, Some("agy is not installed"))
    } else if facts.pi.as_deref() != Some(requirements.pi.as_str()) {
        (
            State::PiMismatch,
            Some("the installed pi version differs from the required version"),
        )
    } else if facts.fabric_sha256.as_deref() != Some(requirements.fabric_sha256.as_str()) {
        (
            State::UpdateNeeded,
            Some("the installed pi-fabric build differs from the required build"),
        )
    } else {
        (State::Ready, None)
    };
    Readiness {
        machine: machine.to_owned(),
        machine_id: Some(machine_id.to_owned()),
        state,
        installed_pi: facts.pi,
        installed_fabric_sha256: facts.fabric_sha256,
        agy: facts.agy,
        detail: detail.map(str::to_owned),
    }
}
