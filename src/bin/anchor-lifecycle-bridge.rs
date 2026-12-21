//! Explicit experiment adapter for an authorized, already scoped runtime.
//! No default state path or entity identity; no automatic review.
use std::{env, fs, io, path::PathBuf};
use transformer_memory_engine::{
    anchor_lifecycle::{AnchorRegistration, AnchorReview},
    state_container,
};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 6 {
        return Err("Usage: anchor-lifecycle-bridge <register|review|list> <state-dir> <state-uuid> <entity-serial> <json-file-or-dash>".into());
    }
    let id = &args[3];
    let serial = &args[4];
    let path = PathBuf::from(&args[2]).join(format!("{id}.tme"));
    match args[1].as_str() {
        "register" => {
            let input: AnchorRegistration = serde_json::from_slice(&fs::read(&args[5])?)?;
            state_container::update(&path,id,serial,|m| m.register_significance_anchor(input).map_err(io::Error::other))?;
            println!("{{\"status\":\"committed\"}}");
        }
        "review" => {
            let input: AnchorReview = serde_json::from_slice(&fs::read(&args[5])?)?;
            let mut receipt = None;
            state_container::update(&path,id,serial,|m| {
                receipt = Some(m.review_significance_anchor(input).map_err(io::Error::other)?);
                Ok(())
            })?;
            println!("{}", serde_json::to_string(&receipt.ok_or("Missing committed anchor receipt")?)?);
        }
        "list" => {
            if args[5] != "-" { return Err("Use - for list".into()); }
            let m = state_container::load(&path,id,serial)?;
            println!("{}", serde_json::to_string(&m.significance_anchors())?);
        }
        _ => return Err("Unknown anchor command".into()),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
