#[path = "../src/workspace.rs"]
mod workspace;

use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path, process::Command};
use workspace::{stage, verify};

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output()?;
    ensure!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn init_repo(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    git(dir, &["init", "-q"])?;
    git(dir, &["config", "user.name", "Test"])?;
    git(dir, &["config", "user.email", "test@example.com"])?;
    git(dir, &["config", "commit.gpgsign", "false"])?;
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

#[test]
fn stages_git_visible_work_and_reuses_or_isolates() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let repo = temp.path().join("source/repo");
    init_repo(&repo)?;
    fs::write(repo.join(".gitignore"), "ignored.log\n")?;
    fs::write(repo.join("tracked.txt"), "base\n")?;
    git(&repo, &["add", ".gitignore", "tracked.txt"])?;
    git(&repo, &["commit", "-q", "-m", "base"])?;
    fs::write(repo.join("tracked.txt"), "modified on source\n")?;
    fs::write(repo.join("untracked.txt"), "new file\n")?;
    fs::write(repo.join("ignored.log"), "skip me\n")?;

    let desired = temp.path().join("home/connectoid");
    let first = stage(&repo, &desired)?;
    assert_eq!(first.root, desired);
    assert_eq!(first.cwd, desired);
    verify(&first.root, &first.manifest)?;
    assert_eq!(
        fs::read_to_string(desired.join("tracked.txt"))?,
        "modified on source\n"
    );
    assert_eq!(
        fs::read_to_string(desired.join("untracked.txt"))?,
        "new file\n"
    );
    assert!(!desired.join("ignored.log").exists());
    assert!(!first.manifest.contains_key("ignored.log"));
    assert!(first.manifest.contains_key("tracked.txt"));
    assert!(first.manifest.contains_key("untracked.txt"));
    assert!(first.manifest.contains_key(".git/HEAD"));
    assert!(git(&desired, &["log", "--oneline"])?.contains("base"));

    let second = stage(&repo, &desired)?;
    assert_eq!(second.root, desired);
    assert_eq!(second.manifest, first.manifest);

    fs::write(desired.join("tracked.txt"), "edit on destination\n")?;
    let third = stage(&repo, &desired)?;
    assert_ne!(third.root, desired);
    assert_eq!(third.root.parent(), desired.parent());
    verify(&third.root, &third.manifest)?;
    assert_eq!(
        fs::read_to_string(third.root.join("tracked.txt"))?,
        "modified on source\n"
    );
    assert_eq!(
        fs::read_to_string(desired.join("tracked.txt"))?,
        "edit on destination\n"
    );
    assert_eq!(
        fs::read_to_string(repo.join("tracked.txt"))?,
        "modified on source\n"
    );
    assert!(verify(&desired, &first.manifest).is_err());

    let fourth = stage(&repo, &desired)?;
    assert_eq!(fourth.root, third.root);
    assert_eq!(fourth.manifest, third.manifest);
    Ok(())
}

#[test]
fn isolates_when_required_file_is_blocked_by_nonempty_directory() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let repo = temp.path().join("repo");
    init_repo(&repo)?;
    fs::write(repo.join("blocked"), "required file\n")?;
    git(&repo, &["add", "blocked"])?;
    git(&repo, &["commit", "-q", "-m", "file"])?;

    let desired = temp.path().join("destination");
    fs::create_dir_all(desired.join("blocked"))?;
    fs::write(desired.join("blocked/child"), "keep me\n")?;

    let staged = stage(&repo, &desired)?;
    assert_ne!(staged.root, desired);
    verify(&staged.root, &staged.manifest)?;
    assert_eq!(
        fs::read_to_string(staged.root.join("blocked"))?,
        "required file\n"
    );
    assert_eq!(
        fs::read_to_string(desired.join("blocked/child"))?,
        "keep me\n"
    );
    assert!(verify(&desired, &staged.manifest).is_err());
    assert_eq!(fs::read_to_string(repo.join("blocked"))?, "required file\n");
    Ok(())
}

#[test]
fn maps_nested_cwd_and_empty_nested_directory() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let repo = temp.path().join("repo");
    init_repo(&repo)?;
    fs::create_dir_all(repo.join("crates/app"))?;
    fs::write(repo.join("root.txt"), "root\n")?;
    fs::write(repo.join("crates/app/main.rs"), "fn main() {}\n")?;
    git(&repo, &["add", "root.txt", "crates/app/main.rs"])?;
    git(&repo, &["commit", "-q", "-m", "tree"])?;

    let desired = temp.path().join("dest");
    let staged = stage(&repo.join("crates/app"), &desired)?;
    assert_eq!(staged.root, desired);
    assert_eq!(staged.cwd, desired.join("crates/app"));
    verify(&staged.root, &staged.manifest)?;
    assert!(staged.manifest.contains_key("crates/app/main.rs"));
    assert!(staged.manifest.contains_key("root.txt"));
    assert_eq!(
        fs::read_to_string(staged.cwd.join("main.rs"))?,
        "fn main() {}\n"
    );

    fs::create_dir_all(repo.join("empty/nested"))?;
    let desired2 = temp.path().join("dest2");
    let staged2 = stage(&repo.join("empty/nested"), &desired2)?;
    assert_eq!(staged2.root, desired2);
    assert_eq!(staged2.cwd, desired2.join("empty/nested"));
    assert!(staged2.cwd.is_dir());
    Ok(())
}

#[test]
fn verify_fails_closed_on_missing_mismatch_extra_type_and_traversal() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("root");
    fs::create_dir_all(root.join("dir"))?;
    fs::write(root.join("dir/file.txt"), "hello\n")?;
    let hash = sha256_hex(b"hello\n");
    let manifest: BTreeMap<String, String> = [("dir/file.txt".to_owned(), hash.clone())]
        .into_iter()
        .collect();
    verify(&root, &manifest)?;

    fs::write(root.join("extra"), "x")?;
    assert!(verify(&root, &manifest).is_err());
    fs::remove_file(root.join("extra"))?;

    fs::write(root.join("dir/file.txt"), "changed\n")?;
    assert!(verify(&root, &manifest).is_err());
    fs::write(root.join("dir/file.txt"), "hello\n")?;
    verify(&root, &manifest)?;

    fs::remove_file(root.join("dir/file.txt"))?;
    fs::create_dir(root.join("dir/file.txt"))?;
    assert!(verify(&root, &manifest).is_err());
    fs::remove_dir(root.join("dir/file.txt"))?;
    fs::write(root.join("dir/file.txt"), "hello\n")?;

    fs::remove_file(root.join("dir/file.txt"))?;
    assert!(verify(&root, &manifest).is_err());
    fs::write(root.join("dir/file.txt"), "hello\n")?;

    let mut bad = manifest.clone();
    bad.insert("../escape".to_owned(), hash.clone());
    assert!(verify(&root, &bad).is_err());
    let mut bad = manifest.clone();
    bad.insert("/absolute".to_owned(), hash.clone());
    assert!(verify(&root, &bad).is_err());
    let mut bad = manifest.clone();
    bad.insert("dir/../file.txt".to_owned(), hash);
    assert!(verify(&root, &bad).is_err());

    std::os::unix::fs::symlink("file.txt", root.join("dir/link"))?;
    assert!(verify(&root, &manifest).is_err());
    Ok(())
}
