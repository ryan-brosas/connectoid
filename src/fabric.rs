use crate::transport::{Remote, clean_path, digest};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const ENTRY: &str = "dist/extension-bootstrap.js";
const LAZY: &str = "dist/fabric-runtime-state.js";

// Hash relative names as well as bytes. The bootstrap and even extension.js
// can be identical while an imported chunk was rebuilt in place.
const TREE: &str = r#"exec bash -euo pipefail -c '
export LC_ALL=C
test "$(realpath -e -- "$1")" = "$1"
cd -- "$1"
test -f package.json; test -f dist/extension.js; test -f dist/extension-bootstrap.js; test -f dist/fabric-runtime-state.js
bad=$(find package.json dist skillsets ! -type f ! -type d -print -quit); test -z "$bad"
find package.json dist skillsets -type f ! -name "*.map" ! -name "*.d.ts" -print0 | sort -z | xargs -0 sha256sum -- | sha256sum | cut -d" " -f1
' build "$1""#;

pub struct Build {
    root: PathBuf,
    pub id: String,
    pub entry: String,
    lazy: String,
}

pub struct Installation {
    pub build: Build,
    base: PathBuf,
    pub root: PathBuf,
    pub current: bool,
}

impl Build {
    pub fn local() -> Result<Self> {
        let root = PathBuf::from(
            env::var_os("PI_FABRIC_ROOT")
                .context("set PI_FABRIC_ROOT to the local Fabric package")?,
        )
        .canonicalize()?;
        let out = Command::new("sh")
            .args(["-eu", "-c", TREE, "build"])
            .arg(&root)
            .output()?;
        ensure!(
            out.status.success(),
            "cannot fingerprint local Fabric build"
        );
        let id = String::from_utf8(out.stdout)?.trim().to_owned();
        ensure!(
            id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid build digest"
        );
        Ok(Self {
            id,
            entry: digest(&fs::read(root.join(ENTRY))?),
            lazy: digest(&fs::read(root.join(LAZY))?),
            root,
        })
    }
    pub fn locate(self, host: &Remote<'_>) -> Result<Installation> {
        let base = PathBuf::from(host.exec(
            r#"realpath -e -- "${PI_FABRIC_ROOT:-$HOME/.pi/agent/npm/node_modules/pi-fabric}""#,
            &[],
            &[],
        )?);
        ensure!(clean_path(&base), "invalid Fabric root");
        let mut root = base.clone();
        let mut current = host.exec(TREE, &[root.to_str().unwrap()], &[])? == self.id;
        if !current {
            root = base.with_file_name(format!(".connectoid-fabric-{}", self.id));
            let path = root.to_str().unwrap();
            if host.exec(
                r#"if test -e "$1" || test -L "$1"; then test ! -L "$1"; echo installed; fi"#,
                &[path],
                &[],
            )? == "installed"
            {
                ensure!(
                    host.exec(TREE, &[path], &[])? == self.id,
                    "damaged pinned Fabric installation"
                );
                current = true;
            }
        }
        Ok(Installation {
            build: self,
            base,
            root,
            current,
        })
    }
}

impl Installation {
    pub fn entry(&self, local: bool) -> PathBuf {
        if local { &self.build.root } else { &self.root }.join(ENTRY)
    }
    pub fn verify(&self, host: &Remote<'_>) -> Result<()> {
        ensure!(
            host.exec(TREE, &[self.root.to_str().unwrap()], &[])? == self.build.id,
            "Fabric build changed"
        );
        Ok(())
    }
    pub fn accepts(&self, receipt: &Value, local: bool) -> bool {
        self.accepts_at(receipt, if local { &self.build.root } else { &self.root })
    }
    fn accepts_at(&self, receipt: &Value, root: &Path) -> bool {
        receipt["toolPath"].as_str() == root.join(ENTRY).to_str()
            && receipt["read"] == true
            && [
                ("entry", ENTRY, &self.build.entry),
                ("lazyRuntime", LAZY, &self.build.lazy),
            ]
            .iter()
            .all(|(key, file, sha)| {
                let row = &receipt["runtime"][*key];
                row["stale"] == false
                    && row["path"].as_str() == root.join(file).to_str()
                    && row["loadedSha256"] == **sha
                    && row["diskSha256"] == **sha
            })
    }

    // Only called from a confirmed move. Never change the package discovered
    // by other sessions. Pi's explicit -e selects this build for the handoff.
    pub fn prepare(
        &self,
        host: &Remote<'_>,
        dir: &Path,
        cwd: &Path,
        agy: &crate::antigravity::Antigravity,
        active: impl Fn() -> Result<()>,
    ) -> Result<()> {
        let mut candidate = self.root.clone();
        if !self.current {
            active()?;
            let file = tempfile::NamedTempFile::new()?;
            let ok = Command::new("tar")
                .current_dir(&self.build.root)
                .args([
                    "-czf",
                    "-",
                    "--exclude=*.map",
                    "--exclude=*.d.ts",
                    "--",
                    "package.json",
                    "dist",
                    "skillsets",
                ])
                .stdout(file.reopen()?)
                .status()?;
            ensure!(ok.success(), "could not archive Fabric runtime");
            let archive = dir.join("fabric.tar.gz");
            let bytes = fs::read(file.path())?;
            host.upload(
                crate::metrics::Payload::Fabric,
                &archive,
                bytes.as_slice(),
                &digest(&bytes),
            )?;
            active()?;
            let path = host.exec(
                r#"umask 077
stage=$(mktemp -d "$(dirname -- "$1")/.connectoid-stage.XXXXXXXXXX")
tar -xzf "$2" --no-same-owner -C "$stage"
if test -d "$1/node_modules"; then ln -s -- "$1/node_modules" "$stage/node_modules"; fi
rm -- "$2"
printf %s "$stage""#,
                &[self.base.to_str().unwrap(), archive.to_str().unwrap()],
                &[],
            )?;
            candidate = PathBuf::from(&path);
            ensure!(
                candidate.parent() == self.root.parent()
                    && candidate
                        .file_name()
                        .is_some_and(|v| v.as_encoded_bytes().starts_with(b".connectoid-stage.")),
                "invalid Fabric stage"
            );
        }
        active()?;
        let path = candidate.to_str().unwrap();
        ensure!(
            host.exec(TREE, &[path], &[])? == self.build.id,
            "staged Fabric differs from approval"
        );
        let proof = host.exec(r#"export PATH="$HOME/.local/bin:$PATH"
cd "$3"
test ! -e "$3/probe.json"
if [ -n "$4" ]; then export AGY_ENGINE=acp; fi
GIT_OPTIONAL_LOCKS=0 CONNECTOID_PROBE_AGY="$4" CONNECTOID_WORKSPACE="$2" CONNECTOID_PROBE=1 timeout 35s pi --offline --mode rpc --no-session -e "$1/dist/extension-bootstrap.js" -e "$3/receipt.ts" </dev/null >/dev/null
cat -- "$3/probe.json""#, &[path,cwd.to_str().unwrap(),dir.to_str().unwrap(), agy.probe_model()], &[])
            .context("destination Pi could not exercise the requested Fabric build")?;
        let receipt: Value = serde_json::from_str(&proof)?;
        agy.check_bridge(&receipt)?;
        ensure!(
            receipt["cwd"].as_str() == dir.to_str()
                && receipt["workspace"].as_str() == cwd.to_str()
                && self.accepts_at(&receipt, &candidate),
            "destination Pi did not prove Fabric identity and file read"
        );
        active()?;
        if !self.current {
            ensure!(
                host.exec(TREE, &[path], &[])? == self.build.id,
                "candidate changed during probe"
            );
            host.exec(
                r#"mv -Tn -- "$1" "$2"; test ! -e "$1""#,
                &[path, self.root.to_str().unwrap()],
                &[],
            )?;
        }
        self.verify(host)
    }
}
