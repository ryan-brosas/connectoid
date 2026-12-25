use crate::metrics::{Payload, Transfer};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, time::Instant};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn clean_path(path: &Path) -> bool {
    path.is_absolute()
        && path.parent().is_some()
        && path
            .components()
            .all(|c| matches!(c, Component::RootDir | Component::Normal(_)))
        && path
            .to_str()
            .is_some_and(|s| !s.chars().any(char::is_control))
}

pub struct Remote<'a> {
    pub machine: &'a str,
    pub id: &'a str,
    pub(crate) transfers: RefCell<Vec<Transfer>>,
}
impl Remote<'_> {
    pub(crate) fn verify_host(&self) -> Result<()> {
        ensure!(
            crate::environment::machine_id(self.machine)?.as_deref() == Some(self.id),
            "Core machine disconnected or changed"
        );
        Ok(())
    }
    pub(crate) fn exec(&self, script: &str, args: &[&str], input: &[u8]) -> Result<String> {
        self.verify_host()?;
        let mut child = Command::new("hc")
            .args([
                "exec",
                "--on",
                self.id,
                "-i",
                "--timeout",
                "90",
                "--",
                "sh",
                "-eu",
                "-c",
                script,
                "connectoid",
            ])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let wrote = child
            .stdin
            .take()
            .context("no Core stdin")?
            .write_all(input);
        let result = child.wait_with_output()?;
        wrote?;
        ensure!(result.status.success(), "remote operation failed");
        Ok(String::from_utf8(result.stdout)?.trim_end().to_owned())
    }

    pub fn allocate(&self, parent: &Path) -> Result<PathBuf> {
        ensure!(clean_path(parent), "invalid workspace parent");
        let path = self.exec(r#"umask 077; test "$(realpath -m -- "$1")" = "$1"; mkdir -p -- "$1"; mktemp -d "$1/connectoid.XXXXXXXXXX""#, &[parent.to_str().unwrap()], &[])?;
        let root = PathBuf::from(path);
        ensure!(
            root.parent() == Some(parent)
                && root
                    .file_name()
                    .is_some_and(|s| s.as_encoded_bytes().starts_with(b"connectoid.")),
            "unexpected workspace location"
        );
        Ok(root)
    }

    /// Keep Core input below its per-call limit. Publish only after checking the complete file.
    pub(crate) fn upload(
        &self,
        kind: Payload,
        dest: &Path,
        reader: impl Read,
        expected: &str,
    ) -> Result<()> {
        let start = Instant::now();
        let mut bytes = 0;
        let result = self.send(dest, reader, expected, &mut bytes);
        self.transfers.borrow_mut().push(Transfer {
            kind,
            bytes,
            elapsed_ms: start.elapsed().as_millis(),
            verified: result.is_ok(),
        });
        result
    }

    fn send(
        &self,
        dest: &Path,
        mut reader: impl Read,
        expected: &str,
        bytes: &mut u64,
    ) -> Result<()> {
        ensure!(clean_path(dest), "invalid remote file");
        let path = dest.to_str().unwrap();
        let tmp = self.exec(r#"umask 077; dir=$(dirname -- "$1"); test "$(realpath -m -- "$dir")" = "$dir"; mkdir -p -- "$dir"; mktemp "$dir/.copy.XXXXXXXXXX""#, &[path], &[])?;
        ensure!(
            Path::new(&tmp).parent() == dest.parent()
                && Path::new(&tmp)
                    .file_name()
                    .is_some_and(|s| s.as_encoded_bytes().starts_with(b".copy.")),
            "unexpected staging file"
        );
        let mut buf = vec![0; 2 * 1024 * 1024];
        loop {
            let count = reader.read(&mut buf)?;
            if count == 0 {
                break;
            }
            self.exec(r#"cat >> "$1""#, &[&tmp], &buf[..count])?;
            *bytes += count as u64;
        }
        self.exec(r#"actual=$(sha256sum < "$1"); test "${actual%% *}" = "$3"; test ! -e "$2"; test ! -L "$2"; ln -T -- "$1" "$2"; rm -- "$1""#, &[&tmp,path,expected], &[])?;
        self.check(dest, expected)
    }

    pub fn check(&self, path: &Path, expected: &str) -> Result<()> {
        ensure!(clean_path(path), "invalid remote file");
        self.exec(r#"test -f "$1"; test ! -L "$1"; actual=$(sha256sum < "$1"); test "${actual%% *}" = "$2""#, &[path.to_str().unwrap(),expected], &[])?;
        Ok(())
    }

    pub fn project(
        &self,
        src: &Path,
        dest: &Path,
        files: &BTreeMap<String, String>,
    ) -> Result<String> {
        let archive = tempfile::NamedTempFile::new()?;
        let ok = Command::new("tar")
            .args(["-cf", "-"])
            .current_dir(src)
            .args(["--", "."])
            .stdout(archive.reopen()?)
            .status()?;
        ensure!(ok.success(), "could not archive staged files");
        let mut hasher = Sha256::new();
        std::io::copy(&mut archive.reopen()?, &mut hasher)?;
        let tar = dest.with_extension("tar");
        self.upload(
            Payload::Project,
            &tar,
            archive.reopen()?,
            &format!("{:x}", hasher.finalize()),
        )?;
        let mut sums = String::new();
        for (rel, hash) in files {
            ensure!(
                !rel.contains(['\n', '\r', '\\'])
                    && Path::new(rel)
                        .components()
                        .all(|c| matches!(c, Component::Normal(_))),
                "unsupported path"
            );
            ensure!(
                fs::symlink_metadata(src.join(rel))?.is_file(),
                "non-regular file"
            );
            sums.push_str(&format!("{hash}  ./{rel}\n"));
        }
        ensure!(!sums.is_empty(), "empty workspace manifest");
        let manifest = dest.with_extension("sha256");
        self.upload(
            Payload::Manifest,
            &manifest,
            sums.as_bytes(),
            &digest(sums.as_bytes()),
        )?;
        self.exec(r#"umask 077; mkdir -- "$1"; cd "$1"; tar --no-same-owner -xf "$2"; rm -- "$2"; sha256sum --strict --status -c "$3""#, &[dest.to_str().unwrap(),tar.to_str().unwrap(),manifest.to_str().unwrap()], &[])?;
        Ok(digest(sums.as_bytes()))
    }

    pub fn recheck(&self, root: &Path, manifest: &str, cwd: &Path) -> Result<()> {
        ensure!(clean_path(root), "invalid remote root");
        self.exec(
            r#"test "$(realpath -- "$1")" = "$1"
cd "$1"
test -d "$4" && test "$(realpath -- "$4")" = "$4" || exit 1
test ! -L "$2"; test -f "$2"
actual=$(sha256sum < "$2"); test "${actual%% *}" = "$3"
invalid=$(find . ! -type d ! -type f -print -quit); test -z "$invalid"
test "$(find . -type f -printf x | wc -c)" -eq "$(wc -l < "$2")"
sha256sum --strict --status -c "$2""#,
            &[
                root.to_str().unwrap(),
                root.with_extension("sha256").to_str().unwrap(),
                manifest,
                cwd.to_str().context("invalid cwd")?,
            ],
            &[],
        )?;
        Ok(())
    }
}
