//! Phase 1 laboratory runner: actual TME commits, fixed synthetic outcomes.
//! No production state, autonomous policy, wall-clock decay or network.
use serde::Serialize;
use std::collections::BTreeMap;
use transformer_memory_engine::{
    adaptive_dynamics::{AdaptiveEvent, AdaptivePolicy},
    memory_event_pipeline::RecallPolicy,
    memory_levels::MemoryLevel,
    retention::{RecallOutcome, RetentionEvent},
    retention_dynamics::RetentionPolicy,
    state_container,
    token_architecture::{TokenInertia, TokenKind},
    Memory, StateToken,
};

const DAY: i64 = 86_400_000;
const MINUTE: i64 = 60_000;
const YEARS: i64 = 20 * 365;
const END: i64 = YEARS + 14;
const CHECKPOINTS: &[i64] = &[
    0, 1, 7, 13, 30, 90, 180, 365, 729, 730, 880, 910, 1095, 1824, 1825, 1830,
    2190, 3650, YEARS - 1, YEARS, YEARS + 1, END,
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Profile {
    name: &'static str,
    retention_rate: f32,
    minimum_gap_hours: i64,
    activation_inertia: f32,
    stability_inertia: f32,
    retention_inertia: f32,
    l3_bonus: f32,
    use_gain: f32,
    review_decay: f32,
}

fn profiles() -> Vec<Profile> {
    let reference = Profile {
        name: "reference", retention_rate: 0.20, minimum_gap_hours: 12,
        activation_inertia: 0.20, stability_inertia: 0.30,
        retention_inertia: 0.70, l3_bonus: 0.50,
        use_gain: 0.30, review_decay: 0.20,
    };
    vec![
        reference,
        Profile { name: "rate_slow", retention_rate: 0.05, ..reference },
        Profile { name: "rate_fast", retention_rate: 0.50, ..reference },
        Profile { name: "retention_inertia_low", retention_inertia: 0.20, ..reference },
        Profile { name: "retention_inertia_high", retention_inertia: 0.95, ..reference },
        Profile { name: "stability_inertia_low", stability_inertia: 0.10, ..reference },
        Profile { name: "stability_inertia_high", stability_inertia: 0.90, ..reference },
        Profile { name: "l3_bonus_off", l3_bonus: 0.0, ..reference },
        Profile { name: "l3_bonus_high", l3_bonus: 0.85, ..reference },
        Profile { name: "activation_fixed", activation_inertia: 1.0, ..reference },
        Profile { name: "gap_48h", minimum_gap_hours: 48, ..reference },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Seed {
    id: &'static str,
    activation: f32,
    stability: f32,
    retention: f32,
    structural_anchor: bool,
}
const SEEDS: &[Seed] = &[
    Seed { id: "spaced", activation: 0.20, stability: 0.55, retention: 0.50, structural_anchor: false },
    Seed { id: "burst", activation: 0.20, stability: 0.01, retention: 0.75, structural_anchor: false },
    Seed { id: "idle", activation: 0.85, stability: 0.85, retention: 0.85, structural_anchor: false },
    Seed { id: "reviewed_idle", activation: 0.85, stability: 0.85, retention: 0.85, structural_anchor: false },
    Seed { id: "rare_event", activation: 0.10, stability: 0.20, retention: 0.40, structural_anchor: true },
    Seed { id: "changed_context", activation: 0.65, stability: 0.85, retention: 0.85, structural_anchor: false },
    Seed { id: "deep_reactivation", activation: 0.05, stability: 0.01, retention: 0.40, structural_anchor: false },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    RecallSuccess,
    RecallFailure,
    ActivationReview,
    // These are explicit reviewed stability targets, not automatic outcomes.
    StabilityHigh,
    StabilityLow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct TimedEvent {
    day: i64,
    minute: i64,
    token: &'static str,
    kind: Kind,
}

fn timeline() -> Vec<TimedEvent> {
    let mut events = Vec::new();
    let mut add = |day, minute, token, kind| events.push(TimedEvent { day, minute, token, kind });
    // Monthly verified recall; no implicit change in stability from success.
    for day in (0..=YEARS).step_by(30) {
        add(day, 0, "spaced", Kind::RecallSuccess);
    }
    // Same 70-observation burst as the original clockwork fixture.
    for day in 0..14 {
        for minute in 0..5 {
            add(day, minute, "burst", Kind::RecallSuccess);
        }
    }
    // An unused memory, and its twin receiving only activation reviews.
    for token in ["idle", "reviewed_idle", "rare_event", "deep_reactivation"] {
        add(0, 0, token, Kind::RecallSuccess);
    }
    for day in (30..=YEARS).step_by(30) {
        add(day, 0, "reviewed_idle", Kind::ActivationReview);
    }
    // One autobiographical-style event held for twenty simulated years.
    // Success is deliberately supplied as a fixture, not inferred retrieval.
    add(YEARS, 0, "rare_event", Kind::RecallSuccess);
    // The failed recall / later success are synthetic outcomes, not a change
    // to the historical observation or a simulated causal explanation.
    for day in (0..=YEARS).step_by(30) {
        let kind = if (730..910).contains(&day) { Kind::RecallFailure }
            else { Kind::RecallSuccess };
        add(day, 0, "changed_context", kind);
    }
    add(730, 1, "changed_context", Kind::StabilityLow);
    add(910, 1, "changed_context", Kind::StabilityHigh);
    // Same deep memory across profiles. First reviewed target is after 5 years.
    for day in 1825..=1830 {
        add(day, 0, "deep_reactivation", Kind::RecallSuccess);
        add(day, 1, "deep_reactivation", Kind::StabilityHigh);
    }
    add(YEARS, 0, "deep_reactivation", Kind::RecallFailure);
    add(YEARS + 1, 0, "deep_reactivation", Kind::RecallSuccess);
    add(YEARS + 14, 0, "deep_reactivation", Kind::RecallSuccess);
    events.sort_by_key(|e| (e.day, e.minute, e.token));
    events
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
struct Counts {
    attempts: usize,
    qualified_successes: usize,
    qualified_failures: usize,
    successes: usize,
    failures: usize,
    activation_reviews: usize,
    stability_reviews: usize,
    level_changes: usize,
    activation_changes: usize,
    retention_changes: usize,
    stability_changes: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Sample {
    token: &'static str,
    activation: f32,
    stability: f32,
    retention: f32,
    score: f64,
    level: &'static str,
    structural_anchor: bool,
    counts: Counts,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Checkpoint {
    day: i64,
    samples: Vec<Sample>,
    // Size of compact Memory JSON, not RAM, disk allocation or a DB benchmark.
    memory_json_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Run {
    profile: Profile,
    initial: Vec<Sample>,
    checkpoints: Vec<Checkpoint>,
    events_processed: usize,
    checkpoint_reload_verified: bool,
    final_tme_bytes: u64,
    final_state_sha256: String,
}

fn initialize(profile: Profile) -> Result<Memory, String> {
    let mut m = Memory::new();
    m.set_memory_l3_inertia_bonus(profile.l3_bonus)?;
    for (i, seed) in SEEDS.iter().enumerate() {
        m.insert(StateToken { id: seed.id.into(), vector: vec![1.0, i as f32] })?;
        m.set_token_kind(seed.id, TokenKind::Memory)?;
        m.set_token_dynamics(seed.id, seed.activation, seed.stability)?;
        m.set_retention_estimate(seed.id, seed.retention)?;
        m.set_token_inertia(seed.id, TokenInertia {
            activation: profile.activation_inertia,
            stability: profile.stability_inertia,
            retention: profile.retention_inertia,
        })?;
        m.set_anchor(seed.id, seed.structural_anchor)?;
    }
    m.validate_state_metadata()?;
    Ok(m)
}

fn samples(m: &Memory, counts: &BTreeMap<&str, Counts>) -> Result<Vec<Sample>, String> {
    SEEDS.iter().map(|seed| {
        let id = seed.id;
        let d = m.dynamics(id).ok_or("Missing dynamics")?;
        let r = m.retention_estimate(id).ok_or("Missing retention")?;
        let level = match m.memory_level(id).ok_or("Missing memory level")? {
            MemoryLevel::L1 => "L1", MemoryLevel::L2 => "L2", MemoryLevel::L3 => "L3",
        };
        Ok(Sample {
            token: id, activation: d.activation, stability: d.stability,
            retention: r, score: (f64::from(d.stability) + f64::from(r)) / 2.0,
            level, structural_anchor: m.is_anchor(id).ok_or("Missing anchor flag")?,
            counts: counts.get(id).ok_or("Missing counters")?.clone(),
        })
    }).collect()
}

fn step(m: &mut Memory, e: TimedEvent, index: usize, profile: Profile, counts: &mut Counts) -> Result<(), String> {
    let old = m.dynamics(e.token).ok_or("Unknown token")?;
    let old_r = m.retention_estimate(e.token).ok_or("Unknown retention")?;
    let old_level = m.memory_level(e.token);
    let activation_policy = AdaptivePolicy { use_gain: profile.use_gain, review_decay: profile.review_decay };
    match e.kind {
        Kind::RecallSuccess | Kind::RecallFailure => {
            let success = e.kind == Kind::RecallSuccess;
            let report = m.apply_recall(RetentionEvent {
                id: format!("clockwork-replay-{index}"),
                token_id: e.token.into(),
                attempted_at_unix_ms: e.day * DAY + e.minute * MINUTE,
                outcome: if success { RecallOutcome::Success } else { RecallOutcome::Failure },
                reference: format!("synthetic-clockwork/{index}"),
            }, RecallPolicy {
                retention: RetentionPolicy {
                    adjustment_rate: profile.retention_rate,
                    minimum_gap_ms: profile.minimum_gap_hours * 60 * MINUTE,
                },
                activation: activation_policy,
            })?;
            counts.attempts += 1;
            if success {
                counts.successes += 1;
                if report.retention.qualified { counts.qualified_successes += 1; }
            } else {
                counts.failures += 1;
                if report.retention.qualified { counts.qualified_failures += 1; }
            }
        }
        Kind::ActivationReview => {
            m.apply_adaptive_event(e.token, AdaptiveEvent::ConsolidationReview, activation_policy)?;
            counts.activation_reviews += 1;
        }
        Kind::StabilityHigh | Kind::StabilityLow => {
            m.apply_stability_target(e.token, if e.kind == Kind::StabilityHigh { 0.90 } else { 0.20 })?;
            counts.stability_reviews += 1;
        }
    }
    let now = m.dynamics(e.token).ok_or("Missing dynamics after event")?;
    let now_r = m.retention_estimate(e.token).ok_or("Missing retention after event")?;
    if old.activation != now.activation { counts.activation_changes += 1; }
    if old.stability != now.stability { counts.stability_changes += 1; }
    if old_r != now_r { counts.retention_changes += 1; }
    if old_level != m.memory_level(e.token) { counts.level_changes += 1; }
    Ok(())
}

fn checkpoint_reload(m: &Memory) -> Result<(Memory, u64), String> {
    // Fresh temporary directory, fixed synthetic identity, never local user data.
    const ID: &str = "c1000000-0000-4000-8000-000000000001";
    const SERIAL: &str = "CLOCKWORK_SIM";
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join(format!("{ID}.tme"));
    state_container::create(&path, ID, SERIAL, m).map_err(|e| e.to_string())?;
    let bytes = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    let restored = state_container::load(&path, ID, SERIAL).map_err(|e| e.to_string())?;
    let before = serde_json::to_value(m).map_err(|e| e.to_string())?;
    let after = serde_json::to_value(&restored).map_err(|e| e.to_string())?;
    if before != after { return Err("Checkpoint changed persistent memory".into()); }
    Ok((restored, bytes))
}

fn replay(profile: Profile, events: &[TimedEvent], days: &[i64], resume_at_year_one: bool) -> Result<Run, String> {
    if days.is_empty() || days.iter().any(|d| !(0..=END).contains(d))
        || days.windows(2).any(|w| w[0] >= w[1])
        || events.iter().any(|e| !(0..=END).contains(&e.day) || !(0..1440).contains(&e.minute))
        || events.windows(2).any(|w| (w[0].day,w[0].minute) > (w[1].day,w[1].minute)) {
        return Err("Invalid chronological simulation schedule".into());
    }
    let mut m = initialize(profile)?;
    let mut counters: BTreeMap<_,_> = SEEDS.iter().map(|s| (s.id, Counts::default())).collect();
    let initial = samples(&m, &counters)?;
    let mut checkpoints = Vec::new();
    let mut cursor = 0;
    let mut resumed = false;
    for &day in days {
        while let Some(&e) = events.get(cursor).filter(|e| e.day <= day) {
            let c = counters.get_mut(e.token).ok_or("Unknown simulation token")?;
            step(&mut m, e, cursor, profile, c)?;
            cursor += 1;
        }
        if resume_at_year_one && day == 365 {
            let (restored, _) = checkpoint_reload(&m)?;
            m = restored;
            resumed = true;
        }
        m.validate_state_metadata()?;
        m.validate_retention_history()?;
        checkpoints.push(Checkpoint {
            day,
            samples: samples(&m, &counters)?,
            memory_json_bytes: serde_json::to_vec(&m).map_err(|e| e.to_string())?.len(),
        });
    }
    let (_, final_tme_bytes) = checkpoint_reload(&m)?;
    use sha2::{Digest, Sha256};
    let final_state_sha256 = format!("{:x}", Sha256::digest(serde_json::to_vec(&m).map_err(|e| e.to_string())?));
    if m.states.len() != SEEDS.len() { return Err("Unexpected token admission/deletion".into()); }
    Ok(Run { profile, initial, checkpoints, events_processed: cursor,
        checkpoint_reload_verified: resumed, final_tme_bytes, final_state_sha256 })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let events = timeline();
    let reference = profiles()[0];
    let resumed = replay(reference, &events, CHECKPOINTS, true)?;
    let continuous = replay(reference, &events, CHECKPOINTS, false)?;
    if resumed.checkpoints != continuous.checkpoints || resumed.final_state_sha256 != continuous.final_state_sha256 {
        return Err("Resume diverged from continuous reference replay".into());
    }
    let mut runs = vec![resumed];
    for profile in profiles().into_iter().skip(1) {
        runs.push(replay(profile, &events, CHECKPOINTS, true)?);
    }
    let report = serde_json::json!({
        "schema": "tme.clockwork.longitudinal.v1",
        "scope": "synthetic explicit dynamics, not measured recall performance",
        "day_ms": DAY,
        "simulated_year_days": 365,
        "last_day": END,
        "reference_resume_matches_continuous": true,
        "event_count": events.len(),
        "seeds": SEEDS,
        "timeline": events,
        "runs": runs,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(run: &Run, day: i64, token: &str) -> Sample {
        run.checkpoints.iter().find(|c| c.day == day).unwrap().samples.iter()
            .find(|s| s.token == token).unwrap().clone()
    }
    #[test]
    fn burst_qualifies_thirteen_gaps_and_keeps_stability_independent() {
        let run = replay(profiles()[0], &timeline(), &[13], false).unwrap();
        let s = at(&run, 13, "burst");
        assert_eq!(s.counts.attempts, 70);
        assert_eq!(s.counts.qualified_successes, 13);
        assert_eq!(s.stability, 0.01);
        assert!(s.retention > 0.75);
    }
    #[test]
    fn twenty_year_gap_does_not_invent_passive_decay() {
        let events: Vec<_> = timeline().into_iter().filter(|e| e.token == "rare_event" || e.token == "idle").collect();
        let run = replay(profiles()[0], &events, &[0, YEARS - 1, YEARS], false).unwrap();
        assert_eq!(at(&run, 0, "idle"), at(&run, YEARS, "idle"));
        assert_eq!(at(&run, 0, "rare_event"), at(&run, YEARS - 1, "rare_event"));
        assert_eq!(at(&run, YEARS, "rare_event").counts.qualified_successes, 1);
    }
    #[test]
    fn activation_review_does_not_change_retention_or_level() {
        let run = replay(profiles()[0], &timeline(), &[0, 365], true).unwrap();
        let before = at(&run, 0, "reviewed_idle");
        let after = at(&run, 365, "reviewed_idle");
        assert!(after.activation < before.activation);
        assert_eq!(after.stability, before.stability);
        assert_eq!(after.retention, before.retention);
        assert_eq!(after.level, before.level);
        assert!(run.checkpoint_reload_verified);
    }
    #[test]
    fn l3_bonus_changes_response_not_event_schedule() {
        let events = timeline();
        let base = replay(profiles()[0], &events, &[1824, 1825], false).unwrap();
        let off = replay(profiles().into_iter().find(|p| p.name == "l3_bonus_off").unwrap(),
            &events, &[1824, 1825], false).unwrap();
        let a = at(&base, 1825, "deep_reactivation");
        let b = at(&off, 1825, "deep_reactivation");
        assert_eq!(a.counts.attempts, b.counts.attempts);
        assert!(b.stability > a.stability);
        assert!(b.retention > a.retention);
    }
    #[test]
    fn checkpoint_resume_matches_continuous_and_replay_is_deterministic() {
        let events = timeline();
        let days = [0, 13, 365, 730, 910, 1095];
        let resumed = replay(profiles()[0], &events, &days, true).unwrap();
        let uninterrupted = replay(profiles()[0], &events, &days, false).unwrap();
        assert_eq!(resumed.checkpoints, uninterrupted.checkpoints);
        assert_eq!(resumed.final_state_sha256, uninterrupted.final_state_sha256);
        assert_eq!(resumed, replay(profiles()[0], &events, &days, true).unwrap());
    }
    #[test]
    fn rejects_reversed_events_and_invalid_checkpoints() {
        let mut events = timeline();
        events.reverse();
        assert!(replay(profiles()[0], &events, &[365], false).is_err());
        assert!(replay(profiles()[0], &timeline(), &[30, 1], false).is_err());
    }
    #[test]
    fn failures_are_reported_separately_and_recovery_is_visible() {
        let run = replay(profiles()[0], &timeline(), &[729, 880, 1095], false).unwrap();
        let before = at(&run, 729, "changed_context");
        let failed = at(&run, 880, "changed_context");
        let recovered = at(&run, 1095, "changed_context");
        assert!(failed.counts.qualified_failures > 0);
        assert!(failed.retention < before.retention);
        assert!(recovered.retention > failed.retention);
        assert!(recovered.stability > failed.stability);
        assert_eq!(recovered.counts.failures, 6);
    }
}
