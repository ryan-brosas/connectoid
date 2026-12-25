use anyhow::{Result, bail};
use connectoid::core::{Identity, status};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, id, cwd] if cmd == "status" => {
            let current = Identity::here(id, cwd)?;
            println!("{}", serde_json::to_string(&status(current))?);
        }
        [cmd, machine] if cmd == "check" => println!(
            "{}",
            serde_json::to_string(&connectoid::environment::preflight(
                machine,
                std::env::var_os("CONNECTOID_REQUIRE_AGY").is_some()
            )?)?
        ),
        [cmd, id] if cmd == "progress" => println!(
            "{}",
            serde_json::to_string(&connectoid::mover::queue(id)?.phase()?)?
        ),
        [cmd, id] if cmd == "cancel" => connectoid::mover::queue(id)?.cancel()?,
        [
            cmd,
            id,
            cwd,
            file,
            machine,
            parent,
            confirm,
            machine_id,
            build,
        ] if cmd == "move" && confirm == "--confirm" => {
            let phase = connectoid::mover::run(
                Identity::here(id, cwd)?,
                file.into(),
                machine,
                parent.into(),
                machine_id,
                build,
            )?;
            println!("{}", serde_json::to_string(&phase)?);
            if phase != connectoid::handoff::Phase::DestinationReady {
                bail!("handoff not completed");
            }
        }
        _ => bail!(
            "usage: connectoid status ID CWD | check MACHINE | move ID CWD FILE MACHINE PARENT --confirm MACHINE_ID BUILD | progress ID | cancel ID"
        ),
    }
    Ok(())
}
