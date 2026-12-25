use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn session_dir(agent: &Path, cwd: &Path) -> Result<PathBuf> {
    let cwd = cwd
        .to_str()
        .context("non-UTF8 workspace")?
        .strip_prefix('/')
        .context("absolute workspace required")?;
    Ok(agent
        .join("sessions")
        .join(format!("--{}--", cwd.replace(['/', '\\', ':'], "-"))))
}

/// A partial last write is invisible during staging, but fatal after source close.
pub fn mapped(file: &Path, id: &str, from: &Path, to: &Path, closed: bool) -> Result<Vec<u8>> {
    ensure!(
        file.symlink_metadata()?.is_file(),
        "expected a regular Pi transcript"
    );
    let bytes = fs::read(file)?;
    let end = bytes
        .iter()
        .rposition(|b| *b == b'\n')
        .context("missing complete header")?
        + 1;
    ensure!(
        !closed || end == bytes.len(),
        "unfinished record after close"
    );
    let mut lines = bytes[..end].split_inclusive(|b| *b == b'\n');
    let mut header: Value = serde_json::from_slice(lines.next().context("empty transcript")?)?;
    ensure!(
        header["type"] == "session"
            && !id.is_empty()
            && header["id"] == id
            && header["cwd"].as_str().map(Path::new) == Some(from),
        "Pi session id or working directory changed"
    );
    header["cwd"] = Value::String(to.to_str().context("non-UTF8 destination")?.to_owned());
    let mut output = serde_json::to_vec(&header)?;
    output.push(b'\n');
    for line in lines {
        let entry: Value = serde_json::from_slice(line)?;
        ensure!(
            entry["type"].is_string() && entry["type"] != "session",
            "invalid Pi record"
        );
        output.extend_from_slice(line);
    }
    Ok(output)
}

/// Refresh only our private staging file. Never truncate an independently edited copy.
pub fn refresh(path: &Path, next: &[u8]) -> Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    if let Ok(meta) = path.symlink_metadata() {
        ensure!(meta.is_file(), "unexpected transcript type");
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    file.lock()?;
    let prior = fs::read(path)?;
    let tail = next
        .strip_prefix(prior.as_slice())
        .context("transcript diverged")?;
    file.write_all(tail)?;
    file.sync_all()?;
    ensure!(fs::read(path)? == next, "transcript verification failed");
    Ok(())
}
