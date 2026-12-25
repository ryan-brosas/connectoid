use connectoid::transcript::{mapped, refresh, session_dir};
use std::{fs, io::Write, path::Path};

#[test]
fn only_b_moves_and_the_complete_tail_arrives_once() -> anyhow::Result<()> {
    let homes = tempfile::tempdir()?;
    let from = Path::new("/mnt/app/sub");
    let to = Path::new("/srv/app/sub");
    let src = session_dir(&homes.path().join("desktop"), from)?;
    let dst = session_dir(&homes.path().join("vps"), to)?;
    assert!(dst.ends_with("sessions/--srv-app-sub--"));
    fs::create_dir_all(&src)?;
    fs::create_dir_all(&dst)?;
    for id in ["A", "B"] {
        fs::write(
            src.join(format!("time_{id}.jsonl")),
            format!(
                "{{\"type\":\"session\",\"id\":\"{id}\",\"cwd\":\"/mnt/app/sub\",\"version\":3}}\n{{\"type\":\"custom\",\"data\":\"/mnt/app/sub"
            ),
        )?;
    }
    let b = src.join("time_B.jsonl");
    let target = dst.join("time_B.jsonl");
    assert!(mapped(&b, "A", from, to, false).is_err());
    assert!(mapped(&b, "B", to, from, false).is_err());
    assert!(mapped(&b, "B", from, to, true).is_err());
    refresh(&target, &mapped(&b, "B", from, to, false)?)?;
    assert_eq!(fs::read_to_string(&target)?.lines().count(), 1);
    writeln!(fs::OpenOptions::new().append(true).open(&b)?, "\"}}")?;
    let complete = mapped(&b, "B", from, to, true)?;
    for _ in 0..2 {
        refresh(&target, &complete)?;
    }
    assert_eq!(fs::read_dir(&dst)?.count(), 1);
    let actual = fs::read_to_string(&target)?;
    let rows: Vec<serde_json::Value> = actual
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], "B");
    assert_eq!(rows[0]["cwd"], "/srv/app/sub");
    assert_eq!(rows[1]["data"], "/mnt/app/sub");
    fs::write(&target, "remote edit")?;
    assert!(refresh(&target, &complete).is_err());
    assert_eq!(fs::read_to_string(target)?, "remote edit");
    Ok(())
}
