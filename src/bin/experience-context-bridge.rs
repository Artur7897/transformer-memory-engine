//! Offline test/runtime adapter for the experience context API.
//! Caller must already be authorized to access this entity's private state.
//! Never selects or writes to an entity state implicitly.
use serde::Deserialize;
use std::{env, fs, io, path::PathBuf};
use transformer_memory_engine::{
    experience_context::{ExperienceInput, ExperienceQuery, PreferenceReview, SessionEnd},
    state_container,
    text_ingestion::{TextDocument, TextSegment},
    Memory,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentInput {
    anchor_id: String,
    title: String,
    anchor_vector: Vec<f32>,
    segment_id: String,
    text: String,
    vector: Vec<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IngestInput {
    experience: ExperienceInput,
    document: DocumentInput,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionStart {
    id: String,
    runtime_id: String,
    model_id: Option<String>,
    at_unix_ms: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    id: String,
    at_unix_ms: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct End {
    id: String,
    end: SessionEnd,
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 6 {
        return Err("Usage: experience-context-bridge <create|session-begin|session-confirm|session-end|ingest|connect|query|timeline|profile-review|profile> <state-dir> <state-uuid> <entity-serial> <json-file-or-dash>".into());
    }
    let dir = PathBuf::from(&args[2]);
    let id = &args[3];
    let serial = &args[4];
    let file = dir.join(format!("{id}.tme"));
    let payload = || -> io::Result<Vec<u8>> { fs::read(&args[5]) };
    match args[1].as_str() {
        "create" => {
            if args[5] != "-" { return Err("Use - for create".into()); }
            fs::create_dir_all(&dir)?;
            state_container::create(&file, id, serial, &Memory::new())?;
        }
        "session-begin" => {
            let input: SessionStart = serde_json::from_slice(&payload()?)?;
            state_container::update(&file,id,serial,|m| m.begin_runtime_session(
                &input.id, &input.runtime_id, input.model_id.as_deref(), input.at_unix_ms
            ).map_err(io::Error::other))?;
        }
        "session-confirm" => {
            let input: Confirmation = serde_json::from_slice(&payload()?)?;
            state_container::update(&file,id,serial,|m| m.confirm_runtime_session(
                &input.id,input.at_unix_ms
            ).map_err(io::Error::other))?;
        }
        "session-end" => {
            let input: End = serde_json::from_slice(&payload()?)?;
            state_container::update(&file,id,serial,|m| m.end_runtime_session(
                &input.id,input.end
            ).map_err(io::Error::other))?;
        }
        "ingest" => {
            let input: IngestInput = serde_json::from_slice(&payload()?)?;
            let doc = TextDocument {
                anchor_id: input.document.anchor_id, title: input.document.title,
                anchor_vector: input.document.anchor_vector,
                source: input.experience.source_reference.clone(),
                segments: vec![TextSegment {id:input.document.segment_id,
                    text:input.document.text, vector:input.document.vector}],
            };
            state_container::update(&file,id,serial,|m| m.ingest_experience(
                input.experience,&doc
            ).map_err(io::Error::other))?;
        }
        "connect" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Connection { from_token_id: String, experience_id: String, initial_weight: f32 }
            let input: Connection = serde_json::from_slice(&payload()?)?;
            state_container::update(&file,id,serial,|m| m.connect_experience(
                &input.from_token_id, &input.experience_id, input.initial_weight
            ).map_err(io::Error::other))?;
        }
        "profile-review" => {
            let input: PreferenceReview = serde_json::from_slice(&payload()?)?;
            state_container::update(&file,id,serial,|m| m.review_perception_preference(
                input
            ).map_err(io::Error::other))?;
        }
        "query" => {
            let input: ExperienceQuery = serde_json::from_slice(&payload()?)?;
            let m = state_container::load(&file,id,serial)?;
            println!("{}", serde_json::to_string(&m.experience_query(&input)?)?);
            return Ok(());
        }
        "timeline" => {
            if args[5] != "-" { return Err("Use - for timeline".into()); }
            let m = state_container::load(&file,id,serial)?;
            println!("{}", serde_json::to_string(&serde_json::json!({
                "sessions": m.runtime_sessions(),
                "confirmed_runtime_ms": m.confirmed_runtime_ms(i64::MAX),
                "scope": "host_confirmed_runtime_intervals_only"
            }))?);
            return Ok(());
        }
        "profile" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct ProfileQuery { cutoff_unix_ms: i64 }
            let input: ProfileQuery = serde_json::from_slice(&payload()?)?;
            let m = state_container::load(&file,id,serial)?;
            println!("{}", serde_json::to_string(&m.perception_profile_as_of(input.cutoff_unix_ms))?);
            return Ok(());
        }
        _ => return Err("Unknown command".into()),
    }
    // Never report a successful change before atomic persistence.
    println!("{{\"status\":\"committed\"}}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
