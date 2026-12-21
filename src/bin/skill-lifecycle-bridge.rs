//! Versioned skill evidence adapter. This is not a tool dispatcher.
use serde::Deserialize;
use serde_json::{json,Value};
use std::{env,fs,io,path::PathBuf};
use transformer_memory_engine::{
    skill_lifecycle::{SkillRevision,SkillReview,SkillScope,SkillTrial},
    state_container,StateToken,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register { definition:SkillRevision, #[serde(default)] new_tokens:Vec<StateToken> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionQuery { skill_id:String,revision:u32,cutoff_unix_ms:i64 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssessmentQuery { skill_id:String,revision:u32,scope:SkillScope,case_id:String,cutoff_unix_ms:i64 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrialQuery { trial_id:String,cutoff_unix_ms:i64 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryQuery { token_id:String,cutoff_unix_ms:i64,limit:usize }

fn run()->Result<(),Box<dyn std::error::Error>> {
    let a:Vec<String>=env::args().collect();
    if a.len()!=6 {
        return Err("Usage: skill-lifecycle-bridge <register|trial|review|revision|analysis|assess|history> <state-dir> <state-uuid> <entity-serial> <json-file>".into());
    }
    let (cmd,id,serial)=(a[1].as_str(),a[3].as_str(),a[4].as_str());
    let path=PathBuf::from(&a[2]).join(format!("{id}.tme"));
    let input=fs::read(&a[5])?;
    if matches!(cmd,"revision"|"analysis"|"assess"|"history") {
        let m=state_container::load(&path,id,serial)?;
        let value=match cmd {
            "revision"=>{
                let q:RevisionQuery=serde_json::from_slice(&input)?;
                serde_json::to_value(m.skill_revision(&q.skill_id,q.revision,q.cutoff_unix_ms).map_err(io::Error::other)?)?
            }
            "analysis"=>{
                let q:TrialQuery=serde_json::from_slice(&input)?;
                serde_json::to_value(m.skill_trial_analysis(&q.trial_id,q.cutoff_unix_ms).map_err(io::Error::other)?)?
            }
            "assess"=>{
                let q:AssessmentQuery=serde_json::from_slice(&input)?;
                serde_json::to_value(m.skill_assess(&q.skill_id,q.revision,&q.scope,&q.case_id,q.cutoff_unix_ms).map_err(io::Error::other)?)?
            }
            _=>{
                let q:HistoryQuery=serde_json::from_slice(&input)?;
                serde_json::to_value(m.skill_step_history(&q.token_id,q.cutoff_unix_ms,q.limit).map_err(io::Error::other)?)?
            }
        };
        println!("{}",serde_json::to_string(&value)?);
        return Ok(());
    }
    if !matches!(cmd,"register"|"trial"|"review") {return Err("Unknown skill command".into());}
    let mut output:Option<Value>=None;
    state_container::update(&path,id,serial,|m| {
        let value=match cmd {
            "register"=>{
                let r:Register=serde_json::from_slice(&input)?;
                let sid=r.definition.skill_id.clone();let rev=r.definition.revision;
                m.register_skill_revision_with_tokens(r.definition,r.new_tokens).map_err(io::Error::other)?;
                json!({"skill_id":sid,"revision":rev,"status":"candidate","gateway_authorization_required":true,"execution_enabled":false})
            }
            "trial"=>{
                let t:SkillTrial=serde_json::from_slice(&input)?;
                let tid=t.id.clone();let time=t.recorded_at_unix_ms;
                m.record_skill_trial(t).map_err(io::Error::other)?;
                serde_json::to_value(m.skill_trial_analysis(&tid,time).map_err(io::Error::other)?)?
            }
            "review"=>{
                let r:SkillReview=serde_json::from_slice(&input)?;
                let cases=r.case_ids.clone();let sid=r.skill_id.clone();let rev=r.revision;
                let scope=r.scope.clone();let cutoff=r.reviewed_at_unix_ms;
                m.review_skill(r).map_err(io::Error::other)?;
                let reports=cases.iter().map(|case|m.skill_assess(&sid,rev,&scope,case,cutoff))
                    .collect::<Result<Vec<_>,_>>().map_err(io::Error::other)?;
                serde_json::to_value(reports)?
            }
            _=>return Err(io::Error::other("Unknown skill command")),
        };
        output=Some(value);Ok(())
    })?;
    println!("{}",serde_json::to_string(&output.ok_or("Missing committed skill receipt")?)?);
    Ok(())
}
fn main() {
    if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}
}
