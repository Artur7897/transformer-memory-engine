use std::{env, io, path::Path, process};
use transformer_memory_engine::pdp_identity::{read_package, verify_state};

const USAGE: &str = "PDP Runtime foundation 0.1.0\nUsage: pdp-runtime inspect <identity.webp>\n       pdp-runtime verify <identity.webp> <state.tme>\n       pdp-runtime --version";

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "--version" => println!("pdp-runtime 0.1.0 (read-only foundation)"),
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
