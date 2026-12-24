use std::{env, io, path::Path, process, thread, time::{Duration, Instant}};
use transformer_memory_engine::pdp_identity::{read_package, verify_state};
use transformer_memory_engine::pdp_lifecycle::{RuntimeSession, status, unix_millis};
use transformer_memory_engine::pdp_perception::{perception_status, sync_perception};

const USAGE: &str = "PDP Runtime temporal perception laboratory 0.3.0\nUsage: pdp-runtime inspect <identity.webp>\n       pdp-runtime verify <identity.webp> <state.tme>\n       pdp-runtime lifecycle-status <identity.webp> <state.tme> <runtime-dir>\n       pdp-runtime lifecycle-run <identity.webp> <state.tme> <runtime-dir> <seconds:1..3600>\n       pdp-runtime perception-sync <identity.webp> <state.tme> <runtime-dir>\n       pdp-runtime perception-status <identity.webp> <state.tme>\n       pdp-runtime --version";

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "--version" => println!("pdp-runtime 0.3.0 (temporal perception laboratory; no tool/model execution)"),
        [cmd] if cmd == "--help" || cmd == "-h" => println!("{USAGE}"),
        [cmd, image] if cmd == "inspect" => {
            let package = read_package(Path::new(image))?;
            println!("{}", serde_json::to_string_pretty(&package)?);
        }
        [cmd, image, state] if cmd == "verify" => {
            let package = read_package(Path::new(image))?;
            let report = verify_state(&package, Path::new(state))?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        [cmd, image, state, dir] if cmd == "lifecycle-status" => {
            let package = read_package(Path::new(image))?;
            let checkpoint = status(&package, Path::new(state), Path::new(dir))?;
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                "checkpoint": checkpoint, "process_liveness_verified": false,
                "ownership_verified": false, "execution_enabled": false
            }))?);
        }
        [cmd, image, state, dir, duration] if cmd == "lifecycle-run" => {
            let seconds = duration.to_str().and_then(|s| s.parse::<u64>().ok())
                .filter(|s| (1..=3600).contains(s))
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Expected 1..3600 seconds"))?;
            let package = read_package(Path::new(image))?;
            let mut session = RuntimeSession::start(&package, Path::new(state), Path::new(dir), unix_millis()?)?;
            let mut last = Instant::now();
            for _ in 0..seconds {
                thread::sleep(Duration::from_secs(1));
                let now = Instant::now();
                let elapsed = u64::try_from(now.duration_since(last).as_millis())?;
                session.checkpoint(elapsed, unix_millis()?)?;
                last = now;
            }
            let stopped = session.finish()?;
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                "checkpoint": stopped, "ownership_verified": false,
                "execution_enabled": false
            }))?);
        }
        [cmd, image, state, dir] if cmd == "perception-sync" => {
            let package = read_package(Path::new(image))?;
            let report = sync_perception(&package, Path::new(state), Path::new(dir))?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        [cmd, image, state] if cmd == "perception-status" => {
            let package = read_package(Path::new(image))?;
            let report = perception_status(&package, Path::new(state))?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE).into()),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ERROR: {e}");
        process::exit(1);
    }
}
