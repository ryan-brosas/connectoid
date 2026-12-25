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
            serde_json::to_string(&connectoid::environment::preflight(machine, false)?)?
        ),
        _ => bail!("usage: connectoid status SESSION_ID CWD | check MACHINE"),
    }
    Ok(())
}
