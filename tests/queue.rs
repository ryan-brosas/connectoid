use connectoid::{handoff::Phase, queue::Queue};
#[test]
fn one_slot_and_cancel_cannot_race_into_close() -> anyhow::Result<()> {
    let home = tempfile::tempdir()?;
    let a = Queue::new(home.path(), "A")?;
    let b = Queue::new(home.path(), "B")?;
    let _a = a.claim()?;
    let _b = b.claim()?;
    assert!(a.claim().is_err());
    let slot = a.try_slot()?.unwrap();
    assert!(b.try_slot()?.is_none());
    a.enter(Phase::Copying)?;
    a.cancel()?;
    assert!(!a.enter(Phase::Closing)?);
    assert_eq!(a.phase()?, Some(Phase::Cancelled));
    drop(slot);
    let _next = b.try_slot()?.unwrap();
    assert!(b.enter(Phase::Closing)?);
    assert!(b.cancel().is_err());
    drop(_b);
    assert!(b.claim().is_err());
    assert!(Queue::new(home.path(), "../x").is_err());
    Ok(())
}
