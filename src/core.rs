use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{env, path::Path, process::Command};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Identity {
    pub id: String,
    pub cwd: String,
    pub pane: Option<String>,
}

impl Identity {
    pub fn here(id: &str, cwd: &str) -> Result<Self> {
        ensure!(
            !id.is_empty() && Path::new(cwd).is_absolute(),
            "Pi session ID and absolute cwd required"
        );
        let pane = env::var("HC_TERMINAL_ID").ok().filter(|s| valid_address(s));
        Ok(Self {
            id: id.into(),
            cwd: cwd.into(),
            pane,
        })
    }
}

pub fn valid_address(s: &str) -> bool {
    s.strip_prefix('t').is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Machine {
    pub name: String,
    pub state: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Binding {
    OutsideCore,
    Unavailable,
    Mismatch,
    CurrentPane,
    Labelled,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub session: Identity,
    pub binding: Binding,
    pub profile: Option<String>,
    pub activity: String,
    pub idle: bool,
    pub machines: Option<Vec<Machine>>,
}

pub fn hc_json(args: &[&str]) -> Result<Value> {
    let out = Command::new("hc").args(args).arg("--json").output()?;
    ensure!(out.status.success(), "Core request failed");
    Ok(serde_json::from_slice(&out.stdout)?)
}

pub fn matches_session(value: &str, id: &str) -> bool {
    !id.is_empty() && (value == id || value.ends_with(&format!("_{id}.jsonl")))
}

pub fn status(session: Identity) -> Status {
    let listing = hc_json(&["ls"]).ok();
    let current = session
        .pane
        .as_deref()
        .and_then(|p| hc_json(&["get", p]).ok());
    inspect(session, listing.as_ref(), current.as_ref())
}

pub fn inspect(session: Identity, listing: Option<&Value>, terminal: Option<&Value>) -> Status {
    let machines = listing.and_then(|v| serde_json::from_value(v["machines"].clone()).ok());
    let mut result = Status {
        binding: if session.pane.is_some() {
            Binding::Unavailable
        } else {
            Binding::OutsideCore
        },
        session,
        activity: "unknown".into(),
        idle: false,
        profile: None,
        machines,
    };
    let (Some(pane), Some(list), Some(t)) = (result.session.pane.as_deref(), listing, terminal)
    else {
        return result;
    };
    if !list["terminals"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|row| row["address"] == pane && row["state"] == "live")
    }) {
        return result;
    }
    let labels = &t["labels"];
    let id = labels["reflex.session"].as_str().unwrap_or_default();
    let app = t["status"]["app"]
        .as_str()
        .or_else(|| labels["reflex.kind"].as_str());
    let cwd = t["foreground"]["cwd"]
        .as_str()
        .filter(|v| !v.is_empty())
        .or_else(|| t["cwd"].as_str());
    if t["address"] != pane
        || t["state"] != "live"
        || !matches!(app, Some("pi" | "pi-fabric"))
        || cwd != Some(&result.session.cwd)
        || (!id.is_empty() && !matches_session(id, &result.session.id))
    {
        result.binding = Binding::Mismatch;
        return result;
    }
    result.binding = if id.is_empty() {
        Binding::CurrentPane
    } else {
        Binding::Labelled
    };
    result.profile = labels["reflex.profile"]
        .as_str()
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    result.activity = match t["status"]["state"].as_str() {
        Some("error" | "done" | "finished") => "finished",
        Some(s @ ("idle" | "working" | "blocked")) => s,
        _ => "unknown",
    }
    .into();
    result.idle = matches!(result.activity.as_str(), "idle" | "finished");
    result
}
