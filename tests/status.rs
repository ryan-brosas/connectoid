use connectoid::core::{Binding, Identity, inspect};
use serde_json::json;

fn current() -> Identity {
    Identity {
        id: "B".into(),
        pane: Some("t2".into()),
        cwd: "/app".into(),
    }
}

#[test]
fn two_sessions_same_folder_use_id_and_pane_not_cwd() {
    let list = json!({"terminals":[{"address":"t1","state":"live"},{"address":"t2","state":"live"}],"machines":[{"name":"vps","state":"connected"},{"name":"spare","state":"disconnected"}]});
    let mut t = json!({"address":"t2","state":"live","cwd":"/old","foreground":{"cwd":"/app"},"labels":{"reflex.session":"/sessions/time_B.jsonl","reflex.profile":"work"},"status":{"app":"pi","state":"working"}});
    let check = |t: &serde_json::Value| inspect(current(), Some(&list), Some(t));
    let b = check(&t);
    assert_eq!(b.binding, Binding::Labelled);
    assert_eq!(b.profile.as_deref(), Some("work"));
    assert_eq!(b.activity, "working");
    assert_eq!(b.machines.unwrap()[1].state, "disconnected");
    t["labels"]["reflex.session"] = json!("A");
    assert_eq!(check(&t).binding, Binding::Mismatch);
    t["labels"] = json!({});
    assert_eq!(check(&t).binding, Binding::CurrentPane);
    t["status"]["app"] = json!("other");
    assert_eq!(check(&t).binding, Binding::Mismatch);
    t["status"]["app"] = json!("pi");
    t["address"] = json!("t1");
    assert_eq!(check(&t).binding, Binding::Mismatch);
}

#[test]
fn stale_get_does_not_revive_a_pane_after_disconnect() {
    let t = json!({"address":"t2","state":"live","cwd":"/app","labels":{"reflex.session":"B"},"status":{"app":"pi","state":"idle"}});
    let live = json!({"terminals":[t.clone()],"machines":[]});
    let empty = json!({"terminals":[],"machines":[]});
    assert!(inspect(current(), Some(&live), Some(&t)).idle);
    for snapshot in [None, Some(&empty)] {
        let held = inspect(current(), snapshot, Some(&t));
        assert_eq!(held.binding, Binding::Unavailable);
        assert_eq!(held.activity, "unknown");
        assert!(!held.idle);
    }
    assert_eq!(
        inspect(current(), Some(&live), Some(&t)).binding,
        Binding::Labelled
    );
}

#[test]
fn no_core_or_missing_snapshot_is_not_a_ready_pane() {
    let result = inspect(current(), None, None);
    assert_eq!(result.binding, Binding::Unavailable);
    assert_eq!(result.machines, None);
    let mut standalone = current();
    standalone.pane = None;
    let list = json!({"machines":[], "terminals":[]});
    let result = inspect(standalone, Some(&list), None);
    assert_eq!(result.binding, Binding::OutsideCore);
    assert_eq!(result.session.id, "B");
    assert_eq!(result.machines, Some(vec![]));
}
