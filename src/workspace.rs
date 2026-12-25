use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    pub root: PathBuf,
    pub cwd: PathBuf,
    pub manifest: BTreeMap<String, String>,
}

pub fn stage(cwd: &Path, desired: &Path) -> Result<Staged> {
    ensure!(cwd.is_absolute(), "project cwd must be absolute");
    ensure!(desired.is_absolute(), "destination root must be absolute");
    let cwd_meta = fs::symlink_metadata(cwd)
        .with_context(|| format!("reading project cwd {}", cwd.display()))?;
    ensure!(
        !cwd_meta.file_type().is_symlink() && cwd_meta.is_dir(),
        "project cwd must be a directory, not a symlink"
    );
    let cwd_real = fs::canonicalize(cwd).context("resolving project cwd")?;
    let root_real = git_toplevel(&cwd_real)?;
    let git_meta = fs::symlink_metadata(root_real.join(".git")).with_context(|| {
        format!(
            "reading Git metadata at {}",
            root_real.join(".git").display()
        )
    })?;
    ensure!(
        !git_meta.file_type().is_symlink(),
        "Git metadata is a symlink; symlinks are not followed"
    );
    ensure!(!git_meta.is_file(), "linked worktrees are not supported");
    ensure!(git_meta.is_dir(), "unsupported Git metadata type");
    let rel_cwd = cwd_real
        .strip_prefix(&root_real)
        .with_context(|| {
            format!(
                "project cwd {} is outside Git root {}",
                cwd.display(),
                root_real.display()
            )
        })?
        .to_path_buf();
    ensure!(
        !rel_cwd.starts_with(".git"),
        "project cwd cannot be inside Git metadata"
    );
    ensure!(
        !desired.starts_with(&root_real) && !root_real.starts_with(desired),
        "destination overlaps project source"
    );

    let manifest = build_manifest(&root_real)?;

    let desired_meta = match fs::symlink_metadata(desired) {
        Ok(meta) => Some(meta),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => {
            return Err(err).with_context(|| format!("reading destination {}", desired.display()));
        }
    };
    if let Some(meta) = &desired_meta
        && !meta.file_type().is_symlink()
        && meta.is_dir()
        && verify(desired, &manifest).is_ok()
        && cwd_present(desired, &rel_cwd)?
    {
        return Ok(Staged {
            root: desired.to_path_buf(),
            cwd: desired.join(&rel_cwd),
            manifest,
        });
    }

    let parent = desired
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .context("destination root needs a parent directory")?;
    let name = desired
        .file_name()
        .and_then(|name| name.to_str())
        .context("destination root name must be valid UTF-8")?;

    let target = if desired_meta.is_none() {
        desired.to_path_buf()
    } else {
        let mut index = 1u64;
        loop {
            let candidate = parent.join(format!("{name}.{index}"));
            match fs::symlink_metadata(&candidate) {
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => break candidate,
                Err(err) => {
                    return Err(err)
                        .with_context(|| format!("reading destination {}", candidate.display()));
                }
                Ok(meta) => {
                    if !meta.file_type().is_symlink()
                        && meta.is_dir()
                        && verify(&candidate, &manifest).is_ok()
                        && cwd_present(&candidate, &rel_cwd)?
                    {
                        return Ok(Staged {
                            root: candidate.clone(),
                            cwd: candidate.join(&rel_cwd),
                            manifest,
                        });
                    }
                }
            }
            index += 1;
            ensure!(index < 100_000, "too many isolated destination copies");
        }
    };

    fs::create_dir_all(parent)
        .with_context(|| format!("creating destination parent {}", parent.display()))?;
    let temp = tempfile::Builder::new()
        .prefix(".connectoid-stage-")
        .tempdir_in(parent)
        .with_context(|| format!("creating staging directory in {}", parent.display()))?;
    let root = temp.path();
    for key in manifest.keys() {
        let src = root_real.join(key);
        let dst = root.join(key);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating directory {}", parent.display()))?;
        }
        copy_regular(&src, &dst).with_context(|| format!("copying {key}"))?;
    }
    fs::create_dir_all(root.join(&rel_cwd))
        .with_context(|| format!("creating staged cwd {}", rel_cwd.display()))?;
    verify(root, &manifest)?;
    fs::rename(root, &target)
        .with_context(|| format!("installing staged project at {}", target.display()))?;
    Ok(Staged {
        cwd: target.join(&rel_cwd),
        root: target,
        manifest,
    })
}

pub fn verify(root: &Path, manifest: &BTreeMap<String, String>) -> Result<()> {
    for (key, digest) in manifest {
        validate_key(key)?;
        ensure!(valid_digest(digest), "invalid sha256 for {key}");
    }
    let meta = fs::symlink_metadata(root)
        .with_context(|| format!("reading destination root {}", root.display()))?;
    ensure!(
        !meta.file_type().is_symlink(),
        "destination root is a symlink"
    );
    ensure!(meta.is_dir(), "destination root is not a directory");
    let mut seen = BTreeSet::new();
    walk_verify(root, root, manifest, &mut seen)?;
    for key in manifest.keys() {
        if seen.contains(key) {
            continue;
        }
        let path = root.join(key);
        match fs::symlink_metadata(&path) {
            Ok(meta) if !meta.file_type().is_symlink() && !meta.is_file() => {
                bail!("destination type mismatch for {key}");
            }
            Ok(_) => bail!("destination missing regular file {key}"),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                bail!("destination missing {key}");
            }
            Err(err) => {
                return Err(err).with_context(|| format!("reading destination {key}"));
            }
        }
    }
    Ok(())
}

fn walk_verify(
    root: &Path,
    dir: &Path,
    manifest: &BTreeMap<String, String>,
    seen: &mut BTreeSet<String>,
) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading destination directory {}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("reading destination directory {}", dir.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .with_context(|| format!("reading destination entry {}", path.display()))?;
        let rel = path
            .strip_prefix(root)
            .context("destination path escaped root")?;
        let key = path_key(rel)?;
        if meta.file_type().is_symlink() {
            bail!("destination contains symlink {key}");
        }
        if meta.is_dir() {
            walk_verify(root, &path, manifest, seen)?;
        } else if meta.is_file() {
            let Some(expected) = manifest.get(&key) else {
                bail!("unexpected destination file {key}");
            };
            let actual = hash_file(&path).with_context(|| format!("hashing {key}"))?;
            ensure!(actual == *expected, "destination bytes differ for {key}");
            seen.insert(key);
        } else {
            bail!("unsupported destination entry {key}");
        }
    }
    Ok(())
}

pub(crate) fn build_manifest(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut manifest = BTreeMap::new();
    for rel in git_files(root)? {
        validate_key(&rel)?;
        ensure!(!rel.starts_with(".git/"), "unexpected Git path {rel}");
        ensure_no_symlink_parents(root, &rel)?;
        let path = root.join(&rel);
        let meta =
            fs::symlink_metadata(&path).with_context(|| format!("missing source path {rel}"))?;
        ensure!(
            !meta.file_type().is_symlink(),
            "symlinks are not followed: {rel}"
        );
        ensure!(meta.is_file(), "unsupported source type: {rel}");
        let digest = hash_file(&path).with_context(|| format!("hashing source {rel}"))?;
        insert_manifest(&mut manifest, rel, digest)?;
    }
    collect_git_metadata(&root.join(".git"), ".git", &mut manifest)?;
    Ok(manifest)
}

fn collect_git_metadata(
    dir: &Path,
    prefix: &str,
    manifest: &mut BTreeMap<String, String>,
) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading Git metadata directory {}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("reading Git metadata directory {}", dir.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("non-UTF-8 path in Git metadata"))?;
        ensure!(
            !name.is_empty() && name != "." && name != ".." && !name.contains('/'),
            "invalid Git metadata name"
        );
        let key = format!("{prefix}/{name}");
        validate_key(&key)?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .with_context(|| format!("reading Git metadata entry {key}"))?;
        if meta.file_type().is_symlink() {
            bail!("symlinks are not followed: {key}");
        }
        if meta.is_dir() {
            collect_git_metadata(&path, &key, manifest)?;
        } else if meta.is_file() {
            let digest = hash_file(&path).with_context(|| format!("hashing source {key}"))?;
            insert_manifest(manifest, key, digest)?;
        } else {
            bail!("unsupported source type: {key}");
        }
    }
    Ok(())
}

pub(crate) fn git_toplevel(cwd: &Path) -> Result<PathBuf> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("running git rev-parse")?;
    ensure!(
        output.status.success(),
        "not a Git project: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let text = String::from_utf8(output.stdout).context("Git root is not valid UTF-8")?;
    let path = PathBuf::from(text.trim_end_matches(['\r', '\n']));
    ensure!(path.is_absolute(), "Git returned a non-absolute root");
    fs::canonicalize(&path).context("resolving Git project root")
}

fn git_files(root: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .context("running git ls-files")?;
    ensure!(
        output.status.success(),
        "listing Git files failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let mut files = Vec::new();
    for raw in output.stdout.split(|byte| *byte == 0) {
        if raw.is_empty() {
            continue;
        }
        let path = std::str::from_utf8(raw).context("Git path is not valid UTF-8")?;
        files.push(path.to_owned());
    }
    Ok(files)
}

fn insert_manifest(
    manifest: &mut BTreeMap<String, String>,
    key: String,
    digest: String,
) -> Result<()> {
    ensure!(
        manifest.insert(key.clone(), digest).is_none(),
        "duplicate source path {key}"
    );
    Ok(())
}

fn validate_key(key: &str) -> Result<()> {
    ensure!(!key.is_empty(), "empty manifest path");
    ensure!(
        !key.starts_with('/') && !key.ends_with('/'),
        "invalid manifest path {key:?}"
    );
    ensure!(!key.contains('\0'), "invalid manifest path {key:?}");
    for segment in key.split('/') {
        ensure!(
            !segment.is_empty() && segment != "." && segment != "..",
            "unsafe manifest path {key:?}"
        );
    }
    ensure!(
        Path::new(key)
            .components()
            .all(|component| matches!(component, Component::Normal(_))),
        "unsafe manifest path {key:?}"
    );
    Ok(())
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn path_key(rel: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for component in rel.components() {
        let Component::Normal(name) = component else {
            bail!("unsafe destination path {}", rel.display());
        };
        let name = name.to_str().context("non-UTF-8 destination path")?;
        parts.push(name);
    }
    let key = parts.join("/");
    validate_key(&key)?;
    Ok(key)
}

fn ensure_no_symlink_parents(root: &Path, rel: &str) -> Result<()> {
    let parent = Path::new(rel).parent().unwrap_or(Path::new(""));
    let mut current = root.to_path_buf();
    for component in parent.components() {
        let Component::Normal(name) = component else {
            bail!("unsafe source path {rel}");
        };
        current.push(name);
        let meta = fs::symlink_metadata(&current)
            .with_context(|| format!("missing source directory {}", current.display()))?;
        ensure!(
            !meta.file_type().is_symlink(),
            "symlinks are not followed: {}",
            current.display()
        );
        ensure!(
            meta.is_dir(),
            "source parent is not a directory: {}",
            current.display()
        );
    }
    Ok(())
}

fn copy_regular(src: &Path, dst: &Path) -> Result<()> {
    let meta =
        fs::symlink_metadata(src).with_context(|| format!("reading source {}", src.display()))?;
    ensure!(
        !meta.file_type().is_symlink(),
        "symlinks are not followed: {}",
        src.display()
    );
    ensure!(meta.is_file(), "unsupported source type: {}", src.display());
    fs::copy(src, dst)
        .with_context(|| format!("copying {} to {}", src.display(), dst.display()))?;
    Ok(())
}

fn cwd_present(root: &Path, rel_cwd: &Path) -> Result<bool> {
    if rel_cwd.as_os_str().is_empty() {
        return Ok(true);
    }
    match fs::symlink_metadata(root.join(rel_cwd)) {
        Ok(meta) => Ok(!meta.file_type().is_symlink() && meta.is_dir()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => {
            Err(err).with_context(|| format!("reading destination cwd {}", rel_cwd.display()))
        }
    }
}

fn hash_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("reading {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in hasher.finalize() {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Ok(output)
}
