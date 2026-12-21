//! Explicit host-driven SLEEP scheduling adapter. Not a host idle detector.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{env, fs, io, path::PathBuf};
use transformer_memory_engine::{lifecycle::TmePhase, sleep_cycle::SleepTarget, state_container};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Begin {
    active_tasks: usize,
    llm_inactive: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step { budget: usize }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt { target: SleepTarget, fingerprint: String }

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = env::args().collect();
    if a.len()!=6 {
        return Err("Usage: sleep-cycle-bridge <enable|disable|begin|step|pause|wake|status|findings|priority|inspect|reviewed|reopen> <state-dir> <state-uuid> <entity-serial> <json-file-or-dash>".into());
    }
    let (cmd,id,serial)= (a[1].as_str(),a[3].as_str(),a[4].as_str());
    let path=PathBuf::from(&a[2]).join(format!("{id}.tme"));
    let needs_input=matches!(cmd,"begin"|"step"|"priority"|"inspect"|"reviewed"|"reopen");
    let input=if needs_input {fs::read(&a[5])?} else {
        if a[5]!="-" {return Err("Use - for commands without input".into());}
        Vec::new()
    };
    if matches!(cmd,"status"|"findings"|"inspect") {
        let m=state_container::load(&path,id,serial)?;
        let result=match cmd {
            "status"=>serde_json::to_value(m.sleep_cycle_status())?,
            "findings"=>serde_json::to_value(m.sleep_cycle_findings())?,
            _=>{
                let t:SleepTarget=serde_json::from_slice(&input)?;
                let f=m.preview_sleep_target(&t).map_err(io::Error::other)?;
                json!({"target":t,"finding":f.as_ref().map(|(f,_)|f),"fingerprint":f.as_ref().map(|(_,fp)|fp)})
            }
        };
        println!("{}",serde_json::to_string(&result)?);
        return Ok(());
    }
    if !matches!(cmd,"enable"|"disable"|"begin"|"step"|"pause"|"wake"|"priority"|"reviewed"|"reopen") {
        return Err("Unknown SLEEP command".into());
    }
    let mut result:Option<Value>=None;
    state_container::update(&path,id,serial,|m| {
        let change:Result<(),String>=(|| {
            match cmd {
                "enable"=>m.enable_sleep_cycle()?,
                "disable"=>m.disable_sleep_cycle()?,
                "begin"=>{
                    let b:Begin=serde_json::from_slice(&input).map_err(|e|e.to_string())?;
                    if !m.sleep_cycle_status().enabled || b.active_tasks!=0 || !b.llm_inactive {
                        return Err("An enabled cycle and an idle runtime are required".into());
                    }
                    if m.lifecycle.phase==TmePhase::Active {m.lifecycle_enter_standby(b.active_tasks)?;}
                    m.lifecycle_begin_sleep(b.llm_inactive)?;
                }
                "step"=>{
                    let s:Step=serde_json::from_slice(&input).map_err(|e|e.to_string())?;
                    result=Some(serde_json::to_value(m.sleep_cycle_step(s.budget)?).map_err(|e|e.to_string())?);
                }
                "pause"=>m.pause_sleep_cycle()?,
                "wake"=>m.lifecycle_wake(),
                "priority"=>m.prioritize_sleep_target(serde_json::from_slice(&input).map_err(|e|e.to_string())?)?,
                "reviewed"|"reopen"=>{
                    let r:Receipt=serde_json::from_slice(&input).map_err(|e|e.to_string())?;
                    if cmd=="reviewed" {m.note_sleep_finding_reviewed(&r.target,&r.fingerprint)?;}
                    else {m.reopen_sleep_finding(&r.target,&r.fingerprint)?;}
                }
                _=>return Err("Unknown command".into()),
            }
            if result.is_none() {
                result=Some(serde_json::to_value(m.sleep_cycle_status()).map_err(|e|e.to_string())?);
            }
            Ok(())
        })();
        change.map_err(io::Error::other)
    })?;
    println!("{}",serde_json::to_string(&result.ok_or("Missing committed SLEEP report")?)?);
    Ok(())
}
fn main() {
    if let Err(e)=run() {eprintln!("{e}");std::process::exit(1);}
}
