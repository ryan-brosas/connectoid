// Readiness tests run against the injected hc runner, plus one real /bin/sh
// run of the fixed remote check. No network, no real host, no hc binary.

use connectoid::environment;

use environment::{Completed, Requirements, Runner, STATIC_CHECK, State, probe, probe_with};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
};

const FABRIC: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const STALE: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";

const LISTING: &str = r#"{"machines":[{"host":"utopia","id":"abc","name":"vps","state":"connected","target":"vps","via":false,"version":"0.1.21"},{"name":"spare","state":"disconnected"}]}"#;

struct Stub {
    listing: (bool, String),
    exec: Option<(bool, String)>,
    calls: RefCell<Vec<Vec<String>>>,
}

impl Stub {
    fn new(listing: (bool, &str), exec: Option<(bool, &str)>) -> Self {
        Self {
            listing: (listing.0, listing.1.into()),
            exec: exec.map(|(ok, out)| (ok, out.into())),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.borrow().clone()
    }
}

impl Runner for Stub {
    fn hc(&self, args: &[&str]) -> anyhow::Result<Completed> {
        self.calls
            .borrow_mut()
            .push(args.iter().map(|a| (*a).to_owned()).collect());
        if args.first() == Some(&"machine") {
            return Ok(Completed {
                success: self.listing.0,
                stdout: self.listing.1.clone().into_bytes(),
            });
        }
        let (success, out) = self.exec.as_ref().expect("hc exec was not expected");
        Ok(Completed {
            success: *success,
            stdout: out.clone().into_bytes(),
        })
    }
}

fn requirements() -> Requirements {
    Requirements {
        pi: "1.11.0".into(),
        fabric_sha256: FABRIC.into(),
        antigravity: false,
    }
}

fn remote(pi: &str, fabric: &str, agy: &str) -> String {
    format!("pi={pi}\nfabric={fabric}\nagy={agy}\n")
}

fn probe_remote(requirements: &Requirements, out: &str) -> environment::Readiness {
    let stub = Stub::new((true, LISTING), Some((true, out)));
    probe_with(&stub, "vps", requirements).expect("probe failed")
}

#[test]
fn ready_host_runs_one_static_check() {
    let stub = Stub::new(
        (true, LISTING),
        Some((true, &remote("1.11.0", FABRIC, "1"))),
    );
    let readiness = probe_with(&stub, "vps", &requirements()).unwrap();
    assert_eq!(readiness.state, State::Ready);
    assert_eq!(readiness.machine, "vps");
    assert_eq!(readiness.machine_id.as_deref(), Some("abc"));
    assert_eq!(readiness.installed_pi.as_deref(), Some("1.11.0"));
    assert_eq!(readiness.installed_fabric_sha256.as_deref(), Some(FABRIC));
    assert_eq!(readiness.detail, None);
    assert_eq!(
        stub.calls(),
        vec![
            vec!["machine", "ls", "--json"],
            vec![
                "exec",
                "--on",
                "vps",
                "--timeout",
                "15",
                "--",
                "sh",
                "-c",
                STATIC_CHECK
            ],
        ]
    );
}

#[test]
fn disconnected_host_never_execs() {
    // Listed as disconnected.
    let stub = Stub::new((true, LISTING), None);
    let readiness = probe_with(&stub, "spare", &requirements()).unwrap();
    assert_eq!(readiness.state, State::Disconnected);
    assert_eq!(readiness.machine_id, None);
    assert_eq!(readiness.installed_pi, None);
    assert_eq!(stub.calls(), vec![vec!["machine", "ls", "--json"]]);
    // Not listed at all.
    let stub = Stub::new((true, LISTING), None);
    let readiness = probe_with(&stub, "ghost", &requirements()).unwrap();
    assert_eq!(readiness.state, State::Disconnected);
    assert_eq!(readiness.machine_id, None);
    assert_eq!(stub.calls().len(), 1);
    // Another machine reaches the same host, but the name is not exact.
    let listing = json!({"machines":[{"name":"vps-alias","target":"vps","state":"connected"}]});
    let stub = Stub::new((true, &listing.to_string()), None);
    assert_eq!(
        probe_with(&stub, "vps", &requirements()).unwrap().state,
        State::Disconnected
    );
    assert_eq!(stub.calls().len(), 1);
}

#[test]
fn stale_same_version_build_needs_update() {
    let out = remote("1.11.0", STALE, "1");
    let readiness = probe_remote(&requirements(), &out);
    assert_eq!(readiness.state, State::UpdateNeeded);
    assert_eq!(readiness.installed_pi.as_deref(), Some("1.11.0"));
    assert_eq!(readiness.installed_fabric_sha256.as_deref(), Some(STALE));
    assert_eq!(serde_json::to_value(State::Ready).unwrap(), "disk_match");
    // A different Pi version is a Pi mismatch.
    let out = remote("1.10.0", FABRIC, "1");
    assert_eq!(probe_remote(&requirements(), &out).state, State::PiMismatch);
}

#[test]
fn pi_mismatch_wins_over_fabric_mismatch() {
    assert_ne!(State::PiMismatch, State::UpdateNeeded);
    let out = remote("1.10.0", STALE, "1");
    let readiness = probe_remote(&requirements(), &out);
    assert_eq!(readiness.state, State::PiMismatch);
    assert_eq!(readiness.installed_pi.as_deref(), Some("1.10.0"));
    assert_eq!(readiness.installed_fabric_sha256.as_deref(), Some(STALE));
}

#[test]
fn connected_host_requires_a_safe_id_and_unambiguous_name() {
    let out = remote("1.11.0", FABRIC, "1");
    // Duplicate exact names are ambiguous and never exec.
    let listing = json!({"machines":[
        {"name":"vps","state":"connected","id":"abc"},
        {"name":"vps","state":"connected","id":"def"}
    ]});
    let stub = Stub::new((true, &listing.to_string()), Some((true, &out)));
    assert!(probe_with(&stub, "vps", &requirements()).is_err());
    assert_eq!(stub.calls().len(), 1);
    // A connected row without an id is refused before exec.
    let listing = json!({"machines":[{"name":"vps","state":"connected"}]});
    let stub = Stub::new((true, &listing.to_string()), Some((true, &out)));
    assert!(probe_with(&stub, "vps", &requirements()).is_err());
    assert_eq!(stub.calls().len(), 1);
    // Empty and unsafe ids are refused before exec.
    for id in ["", "bad id", "--on", "vps\n", "é"] {
        let listing = json!({"machines":[{"name":"vps","state":"connected","id":id}]});
        let stub = Stub::new((true, &listing.to_string()), Some((true, &out)));
        assert!(probe_with(&stub, "vps", &requirements()).is_err(), "{id:?}");
        assert_eq!(stub.calls().len(), 1, "{id:?}");
    }
    // A disconnected exact row needs no id and reports none.
    let listing = json!({"machines":[{"name":"vps","state":"disconnected"}]});
    let stub = Stub::new((true, &listing.to_string()), None);
    let readiness = probe_with(&stub, "vps", &requirements()).unwrap();
    assert_eq!(readiness.state, State::Disconnected);
    assert_eq!(readiness.machine_id, None);
    assert_eq!(stub.calls().len(), 1);
}

#[test]
fn agy_is_required_only_for_antigravity() {
    let out = remote("1.11.0", FABRIC, "0");
    assert_eq!(probe_remote(&requirements(), &out).state, State::Ready);
    let mut antigravity = requirements();
    antigravity.antigravity = true;
    let readiness = probe_remote(&antigravity, &out);
    assert_eq!(readiness.state, State::MissingAgy);
    assert!(!readiness.agy);
    let out = remote("1.11.0", FABRIC, "1");
    let readiness = probe_remote(&antigravity, &out);
    assert_eq!(readiness.state, State::Ready);
    assert!(readiness.agy);
}

#[test]
fn missing_pi_or_fabric_is_not_ready() {
    let out = remote("", FABRIC, "1");
    let readiness = probe_remote(&requirements(), &out);
    assert_eq!(readiness.state, State::MissingPi);
    assert_eq!(readiness.installed_pi, None);
    let out = remote("1.11.0", "", "1");
    let readiness = probe_remote(&requirements(), &out);
    assert_eq!(readiness.state, State::MissingFabric);
    assert_eq!(readiness.installed_fabric_sha256, None);
    let out = remote("", "", "0");
    assert_eq!(probe_remote(&requirements(), &out).state, State::MissingPi);
}

#[test]
fn unknown_failures_are_errors_not_states() {
    // hc exec failed.
    let stub = Stub::new((true, LISTING), Some((false, "")));
    assert!(probe_with(&stub, "vps", &requirements()).is_err());
    // hc machine ls failed.
    let stub = Stub::new((false, ""), None);
    assert!(probe_with(&stub, "vps", &requirements()).is_err());
    // Malformed machine list.
    for listing in [
        "",
        "not json",
        "{}",
        r#"{"machines":{}}"#,
        r#"{"machines":[{"state":"connected"}]}"#,
        r#"{"machines":"vps"}"#,
    ] {
        let stub = Stub::new((true, listing), None);
        assert!(
            probe_with(&stub, "vps", &requirements()).is_err(),
            "{listing}"
        );
    }
    // Malformed remote output.
    for out in [
        "",
        "garbage\n",
        "pi=1.11.0\nfabric=abc\n",
        "pi=1.11.0\nfabric=x\nagy=1\n",
        "pi=1.11.0\nfabric=abc\nagy=1\n",
        "pi=1.11.0\nfabric=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nagy=yes\n",
        "pi=1.11.0\npi=1.11.0\nfabric=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nagy=1\n",
        "pi=1.11.0\nfabric=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nagy=1\nextra=1\n",
        "pi=1.11.0\nfabric=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nagy=1\n\n",
        "pi=1.1\x071.0\nfabric=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nagy=1\n",
    ] {
        let stub = Stub::new((true, LISTING), Some((true, out)));
        assert!(
            probe_with(&stub, "vps", &requirements()).is_err(),
            "{out:?}"
        );
    }
}

#[test]
fn bad_machine_names_are_rejected_before_any_hc_call() {
    let long = "v".repeat(65);
    for name in [
        "",
        " ",
        "-oProxyCommand=x",
        "--on",
        "vps;rm -rf /",
        "a b",
        "vps\n",
        "..",
        "vps@host",
        &long,
    ] {
        let stub = Stub::new(
            (true, LISTING),
            Some((true, &remote("1.11.0", FABRIC, "1"))),
        );
        assert!(
            probe_with(&stub, name, &requirements()).is_err(),
            "{name:?}"
        );
        assert!(stub.calls().is_empty(), "{name:?} reached hc");
    }
    // The default probe validates before it spawns hc.
    assert!(probe("-oProxyCommand=x", &requirements()).is_err());
    assert!(probe("", &requirements()).is_err());
    // The id lookup validates the name before it spawns hc.
    assert!(environment::machine_id("-oProxyCommand=x").is_err());
    assert!(environment::machine_id("").is_err());
}

fn static_check(home: &Path, root: Option<&Path>, path: &str) -> String {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(STATIC_CHECK)
        .env_clear()
        .env("HOME", home)
        .env("PATH", path);
    if let Some(root) = root {
        command.env("PI_FABRIC_ROOT", root);
    }
    let out = command.output().expect("/bin/sh runs");
    assert!(out.status.success(), "static check failed: {}", out.status);
    String::from_utf8(out.stdout).expect("utf-8")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// A path that holds only the tools the static check needs, so the test never
/// sees this machine's own pi or agy.
fn tools_bin(dir: &Path, pi: Option<&str>, with_agy: bool) -> String {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for tool in ["tr", "head", "cut", "sha256sum"] {
        let source = ["/usr/bin", "/bin"]
            .iter()
            .map(|d| Path::new(d).join(tool))
            .find(|p| p.exists())
            .expect("core tool exists");
        symlink(source, bin.join(tool)).unwrap();
    }
    let script = |name: &str, body: &str| {
        let file = bin.join(name);
        fs::write(&file, body).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    };
    if let Some(pi) = pi {
        script("pi", &format!("#!/bin/sh\necho {pi}\n"));
    }
    if with_agy {
        script("agy", "#!/bin/sh\necho fake-agy\n");
    }
    bin.display().to_string()
}

#[test]
fn static_check_reads_the_installed_files_only() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let root = home.join(".pi/agent/npm/node_modules/pi-fabric");
    fs::create_dir_all(root.join("dist")).unwrap();
    let build = b"export const bootstrap = 1;\n";
    fs::write(root.join("dist/extension-bootstrap.js"), build).unwrap();
    let expected = sha256_hex(build);
    let path = tools_bin(&dir.path().join("plain"), Some("1.11.0"), false);

    // The standard ~/.pi/agent layout, with PI_FABRIC_ROOT unset.
    let text = static_check(&home, None, &path);
    assert!(text.contains("pi=1.11.0\n"), "{text}");
    assert!(text.contains(&format!("fabric={expected}\n")), "{text}");
    assert!(text.contains("agy=0\n"), "{text}");
    let mut wanted = requirements();
    wanted.fabric_sha256 = expected.clone();
    let stub = Stub::new((true, LISTING), Some((true, &text)));
    let readiness = probe_with(&stub, "vps", &wanted).unwrap();
    assert_eq!(readiness.state, State::Ready, "{text}");
    assert_eq!(
        readiness.installed_fabric_sha256.as_deref(),
        Some(&*expected)
    );

    // An explicit PI_FABRIC_ROOT wins, and an installed agy is reported.
    let explicit = dir.path().join("elsewhere");
    fs::create_dir_all(explicit.join("dist")).unwrap();
    let other = b"export const bootstrap = 2;\n";
    fs::write(explicit.join("dist/extension-bootstrap.js"), other).unwrap();
    let path = tools_bin(&dir.path().join("agy"), Some("1.11.0"), true);
    let text = static_check(&home, Some(&explicit), &path);
    assert!(text.contains(&sha256_hex(other)), "{text}");
    assert!(!text.contains(&expected), "{text}");
    assert!(text.contains("agy=1\n"), "{text}");

    // No installed Fabric build.
    let empty = dir.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let text = static_check(&home, Some(&empty), &path);
    assert!(text.contains("fabric=\n"), "{text}");
    let stub = Stub::new((true, LISTING), Some((true, &text)));
    assert_eq!(
        probe_with(&stub, "vps", &wanted).unwrap().state,
        State::MissingFabric
    );

    // No pi on the path.
    let path = tools_bin(&dir.path().join("nopi"), None, false);
    let text = static_check(&home, None, &path);
    assert!(text.contains("pi=\n"), "{text}");
    let stub = Stub::new((true, LISTING), Some((true, &text)));
    assert_eq!(
        probe_with(&stub, "vps", &wanted).unwrap().state,
        State::MissingPi
    );
}
