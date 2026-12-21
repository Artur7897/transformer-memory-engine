//! Host-owned, scoped acquisition coordinator; never dispatches external I/O.
use serde::Deserialize;
use serde_json::{json,Value};
use std::{env,fs,io,path::PathBuf};
use transformer_memory_engine::{
    adaptive_acquisition::{AdaptiveAcquisitionRequest,ClosureRecord,ExternalResult,SourceOffer},
    state_container,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offers { session_id:String, offers:Vec<SourceOffer> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionId { session_id:String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResultInput { session_id:String, attempt_number:usize, result:ExternalResult }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseInput { session_id:String, closure:ClosureRecord }

fn run()->Result<(),Box<dyn std::error::Error>> {
    let a:Vec<String>=env::args().collect();
    if a.len()!=6 {
        return Err("Usage: adaptive-acquisition-bridge <start|plan|advance|result|status|close> <state-dir> <state-uuid> <entity-serial> <json-file>".into());
    }
    let (cmd,id,serial)=(a[1].as_str(),a[3].as_str(),a[4].as_str());
    let path=PathBuf::from(&a[2]).join(format!("{id}.tme"));
    let input=fs::read(&a[5])?;
    if matches!(cmd,"plan"|"status") {
        let m=state_container::load(&path,id,serial)?;
        let value=if cmd=="plan" {
            let r:Offers=serde_json::from_slice(&input)?;
            serde_json::to_value(m.adaptive_acquisition_plan(&r.session_id,&r.offers).map_err(io::Error::other)?)?
        } else {
            let r:SessionId=serde_json::from_slice(&input)?;
            serde_json::to_value(m.adaptive_acquisition_get(&r.session_id).ok_or("Unknown adaptive session")?)?
        };
        println!("{}",serde_json::to_string(&value)?);
        return Ok(());
    }
    if !matches!(cmd,"start"|"advance"|"result"|"close") {return Err("Unknown acquisition command".into());}
    let mut output:Option<Value>=None;
    state_container::update(&path,id,serial,|m| {
        let report=match cmd {
            "start"=>{
                let r:AdaptiveAcquisitionRequest=serde_json::from_slice(&input)?;
                let sid=r.id.clone();
                m.adaptive_acquisition_start(r).map_err(io::Error::other)?;
                json!({"session_id":sid,"status":"started"})
            }
            "advance"=>{
                let r:Offers=serde_json::from_slice(&input)?;
                serde_json::to_value(m.adaptive_acquisition_advance(&r.session_id,&r.offers).map_err(io::Error::other)?)?
            }
            "result"=>{
                let r:ResultInput=serde_json::from_slice(&input)?;
                m.adaptive_acquisition_record_result(&r.session_id,r.attempt_number,r.result).map_err(io::Error::other)?;
                json!({"session_id":r.session_id,"attempt_number":r.attempt_number,"status":"recorded","knowledge_admitted":false})
            }
            "close"=>{
                let r:CloseInput=serde_json::from_slice(&input)?;
                m.adaptive_acquisition_close(&r.session_id,r.closure).map_err(io::Error::other)?;
                json!({"session_id":r.session_id,"status":"closed"})
            }
            _=>return Err(io::Error::other("Unknown acquisition command")),
        };
        output=Some(report);Ok(())
    })?;
    println!("{}",serde_json::to_string(&output.ok_or("Missing committed acquisition receipt")?)?);
    Ok(())
}
fn main() {
    if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}
}
