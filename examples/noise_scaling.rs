//! Phase 6: deterministic growing synthetic corpus, actual TME graph retrieval,
//! and exact cosine retrieval baselines. No model, network or production state.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::time::Instant;
use transformer_memory_engine::{state_container, Memory, StateToken};

#[path = "noise_review/mod.rs"]
mod review;

const DIMS: usize = 32;
const TASKS: usize = 24;
const POSITIVE: usize = 20;
const K: usize = 5;
const STATE_ID: &str = "c6000000-0000-4000-8000-000000000001";
const SERIAL: &str = "NOISE_LAB";
const SEEDS: &[u64] = &[17, 91, 203];
const CHECKPOINTS: &[(u32, usize)] = &[(0,64),(1,512),(5,4096),(20,32768)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Method { GlobalCosine, MetadataStrict, MetadataPermissive, ReachableCosine, GraphRaw, GraphGuarded, Hybrid }

const METHODS: &[Method] = &[
    Method::GlobalCosine, Method::MetadataStrict, Method::MetadataPermissive,
    Method::ReachableCosine, Method::GraphRaw, Method::GraphGuarded, Method::Hybrid,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Cohort { Direct, Indirect, MissingLink, NoisyLink, Ambiguous, Unanswerable }
const COHORTS: &[Cohort] = &[
    Cohort::Direct, Cohort::Indirect, Cohort::MissingLink,
    Cohort::NoisyLink, Cohort::Ambiguous, Cohort::Unanswerable,
];
fn cohort(task: usize) -> Cohort { COHORTS[task / 4] }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="snake_case")]
enum Source { VerifiedReceipt, ModelStatement }

#[derive(Clone, Debug, Serialize)]
struct Document {
    id: String,
    vector: Vec<f32>,
    // Normalized only for efficient exact-cosine baseline; not a new TME index.
    #[serde(skip)]
    unit: Vec<f32>,
    declared_context: Option<usize>,
    interface_version: u32,
    source: Source,
    reference: String,
    available_year: u32,
}

struct Corpus {
    memory: Memory,
    docs: Vec<Document>,
    by_id: BTreeMap<String,usize>,
    expected: Vec<Option<usize>>,
    queries: Vec<Vec<f32>>,
    year: u32,
    version: u32,
    noise: usize,
    rng: u64,
}

fn require(ok: bool, msg: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg.into()) }
}

fn root(task: usize) -> String { format!("context-{task:02}") }
fn bridge(task: usize) -> String { format!("bridge-{task:02}") }
fn normalized(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x*x).sum::<f32>().sqrt();
    v.iter().map(|x| x/n).collect()
}
fn query(task: usize) -> Vec<f32> {
    let mut v = vec![0.;DIMS];
    // Four similar task families plus a weaker context-specific feature.
    v[task % 4] = 1.;
    v[4+task] = 0.22;
    v
}
fn near(task: usize, delta: f32, axis: usize) -> Vec<f32> {
    let mut v=query(task);
    v[28+axis%4]=delta;
    v
}

impl Corpus {
    fn new(seed: u64) -> Result<Self,String> {
        let mut m=Memory::new();
        for task in 0..TASKS {
            for id in [root(task),bridge(task)] {
                m.insert(StateToken{id,vector:vec![0.1;DIMS]})?;
            }
            if cohort(task)==Cohort::Indirect {
                m.reinforce(&root(task),&bridge(task),0.95)?;
            }
        }
        Ok(Self {
            memory:m,docs:vec![],by_id:BTreeMap::new(),expected:vec![None;TASKS],
            queries:(0..TASKS).map(query).collect(),year:0,version:0,noise:0,rng:seed,
        })
    }
    fn random(&mut self) -> u64 {
        self.rng=self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.rng >> 32
    }
    fn install(&mut self,vector:Vec<f32>,context:Option<usize>,version:u32,
        source:Source,reference:Option<String>,link:Option<(String,f32)>) -> Result<usize,String>
    {
        let index=self.docs.len();
        let id=format!("doc-{index:08}");
        let d=Document {
            id:id.clone(),unit:normalized(&vector),vector:vector.clone(),declared_context:context,
            interface_version:version,source,
            reference:reference.unwrap_or_else(|| format!("fixture:source/{index}")),available_year:self.year,
        };
        self.memory.insert(StateToken{id:id.clone(),vector})?;
        if let Some((from,weight))=link { self.memory.reinforce(&from,&id,weight)?; }
        self.by_id.insert(id,index);
        self.docs.push(d);
        Ok(index)
    }
    /// Accumulate records from a new version, without removing old entries.
    /// Expected answers are evaluation labels, never used by the rankers.
    fn advance(&mut self,year:u32,noise_total:usize) -> Result<(),String> {
        require(self.version==0 || year>self.year,"Non-chronological corpus checkpoint")?;
        require(noise_total>=self.noise,"Noise count decreased")?;
        self.year=year;
        self.version+=1;
        let version=self.version;
        let previous=self.expected.clone();
        for task in 0..TASKS {
            let group=cohort(task);
            if group==Cohort::Unanswerable {
                self.expected[task]=None;
                self.install(near(task,0.01,task),Some(task),version,
                    Source::ModelStatement,None,Some((root(task),1.0)))?;
                continue;
            }
            // The true answer is not guaranteed to have the closest embedding.
            let delta=0.16+(self.random()%35) as f32/100.0;
            let declared=if group==Cohort::Indirect {None} else {Some(task)};
            let link=match group {
                Cohort::Indirect=>Some((bridge(task),0.95)),
                Cohort::MissingLink=>None,
                Cohort::NoisyLink=>Some((root(task),0.65)),
                _=>Some((root(task),0.90)),
            };
            let index=self.install(near(task,delta,task+version as usize),declared,version,
                Source::VerifiedReceipt,None,link)?;
            self.expected[task]=Some(index);
            if matches!(group,Cohort::NoisyLink|Cohort::Ambiguous) {
                // Adversarial control: a misleading record with plausible
                // current metadata and a verified-receipt label. Neither
                // metadata nor a graph edge can prove semantic correctness.
                let link=if group==Cohort::NoisyLink {Some((root(task),1.0))} else {None};
                self.install(near(task,0.03,task),Some(task),version,Source::VerifiedReceipt,None,link)?;
            }
        }
        for i in self.noise..noise_total {
            let task=(self.random() as usize)%TASKS;
            let tag=(self.random() as usize)%POSITIVE;
            match i%4 {
                0=>{
                    // Broad unrelated observations with real-looking metadata.
                    let mut v=vec![0.;DIMS];
                    for x in &mut v { *x=(self.random()%2001) as f32/1000.-1.; }
                    if v.iter().all(|x|*x==0.) { v[0]=1.; }
                    let link=if cohort(tag)==Cohort::NoisyLink && i%5==0 {Some((root(tag),0.6))} else {None};
                    self.install(v,Some(tag),version,Source::VerifiedReceipt,None,link)?;
                }
                1=>{
                    // Semantically similar but explicitly different context.
                    let other=(task+1)%POSITIVE;
                    let delta=0.01+(self.random()%10) as f32/100.;
                    let link=if i%8==1 {Some((root(task),0.9))} else {None};
                    self.install(near(task,delta,i),Some(other),version,Source::VerifiedReceipt,None,link)?;
                }
                2=>{
                    // Late-arriving copies of already available old records.
                    let old_task=task%POSITIVE;
                    if let Some(index)=previous[old_task] {
                        let old=self.docs[index].clone();
                        self.install(old.vector,old.declared_context,old.interface_version,old.source,
                            Some(old.reference),Some((root(old_task),0.8)))?;
                    } else {
                        // Version zero represents older background material,
                        // not an eligible answer for the first active version.
                        self.install(near(task,0.02,i),Some(task),0,Source::VerifiedReceipt,None,
                            Some((root(task),0.8)))?;
                    }
                }
                _=>{
                    self.install(near(task,0.005,i),Some(task),version,Source::ModelStatement,None,
                        if i%8==3 {Some((root(task),0.98))} else {None})?;
                }
            }
        }
        self.noise=noise_total;
        self.memory.validate_state_metadata()?;
        Ok(())
    }

    fn eligible(&self,index:usize,task:usize,allow_unknown:bool)->bool {
        let d=&self.docs[index];
        d.available_year<=self.year && d.interface_version==self.version
            && d.source==Source::VerifiedReceipt
            && (d.declared_context==Some(task) || (allow_unknown && d.declared_context.is_none()))
    }

    // Exact cosine with cached normalized vectors, prefiltering when requested.
    // Maintains a bounded top-k list rather than sorting the full corpus.
    fn flat(&self,task:usize,filter:Option<bool>)->Vec<usize> {
        let q=normalized(&self.queries[task]);
        let mut best:Vec<(usize,f32)>=Vec::with_capacity(K+1);
        for (i,d) in self.docs.iter().enumerate() {
            if d.available_year>self.year || filter.is_some_and(|allow|!self.eligible(i,task,allow)) {continue;}
            let score=q.iter().zip(&d.unit).map(|(a,b)|a*b).sum::<f32>();
            let pos=best.partition_point(|(other,s)|s.total_cmp(&score).is_gt()
                || (s.total_cmp(&score).is_eq() && self.docs[*other].id<d.id));
            if pos<K {
                best.insert(pos,(i,score));
                if best.len()>K {best.pop();}
            }
        }
        best.into_iter().map(|(i,_)|i).collect()
    }
    // Stronger ablation: the same real graph scope and metadata guard,
    // but exact cosine instead of TME's path/semantic combination.
    fn reachable_cosine(&self,task:usize)->Result<Vec<usize>,String> {
        let q=normalized(&self.queries[task]);
        let graph=self.memory.learning_b_weighted_preview(&root(task),2,self.memory.states.len().max(1))?;
        let mut candidates:Vec<_>=graph.states.iter()
            .filter_map(|s|self.by_id.get(&s.token_id).copied())
            .filter(|&i|self.eligible(i,task,true))
            .map(|i|(i,q.iter().zip(&self.docs[i].unit).map(|(a,b)|a*b).sum::<f32>()))
            .collect();
        candidates.sort_by(|(a,sa),(b,sb)|sb.total_cmp(sa)
            .then_with(||self.docs[*a].id.cmp(&self.docs[*b].id)));
        Ok(candidates.into_iter().take(K).map(|(i,_)|i).collect())
    }

    fn graph(&self,task:usize,guarded:bool)->Result<Vec<usize>,String> {
        let p=self.memory.learning_b_semantic_preview(&root(task),&self.queries[task],2,
            self.memory.states.len().max(1))?;
        Ok(p.candidates.iter().filter_map(|c|self.by_id.get(&c.token_id).copied())
            .filter(|&i| self.docs[i].available_year<=self.year && (!guarded || self.eligible(i,task,true)))
            .take(K).collect())
    }
    fn rank(&self,method:Method,task:usize)->Result<Vec<usize>,String> {
        Ok(match method {
            Method::GlobalCosine=>self.flat(task,None),
            Method::MetadataStrict=>self.flat(task,Some(false)),
            Method::MetadataPermissive=>self.flat(task,Some(true)),
            Method::ReachableCosine=>self.reachable_cosine(task)?,
            Method::GraphRaw=>self.graph(task,false)?,
            Method::GraphGuarded=>self.graph(task,true)?,
            Method::Hybrid=>{
                // Wrapper policy, not an existing autonomous TME decision.
                // Fall back only if no eligible graph candidate exists.
                let g=self.graph(task,true)?;
                if g.is_empty() {self.flat(task,Some(false))} else {g}
            }
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
struct Counts {
    queries: usize,
    answerable: usize,
    unanswerable: usize,
    top1: usize,
    hit5: usize,
    false_top1: usize,
    missed_answerable: usize,
    abstained_unanswerable: usize,
    false_unanswerable: usize,
    stale_top1: usize,
    wrong_declared_context_top1: usize,
    model_statement_top1: usize,
    incorrect_but_eligible_top1: usize,
    reciprocal_rank_units: u64,
}
impl Counts {
    fn observe(&mut self,c:&Corpus,task:usize,ranked:&[usize]) {
        self.queries+=1;
        let expected=c.expected[task];
        let first=ranked.first().copied();
        if let Some(correct)=expected {
            self.answerable+=1;
            if first==Some(correct) {self.top1+=1;}
            else if first.is_some() {self.false_top1+=1;}
            else {self.missed_answerable+=1;}
            if let Some(pos)=ranked.iter().position(|&i|i==correct) {
                self.hit5+=1;
                // 60 is divisible by all possible ranks 1..5.
                self.reciprocal_rank_units+=60/(pos as u64+1);
            }
        } else {
            self.unanswerable+=1;
            if first.is_none() {self.abstained_unanswerable+=1;}
            else {self.false_unanswerable+=1;}
        }
        if let Some(i)=first {
            let d=&c.docs[i];
            if d.interface_version!=c.version {self.stale_top1+=1;}
            if d.declared_context.is_some_and(|ctx|ctx!=task) {self.wrong_declared_context_top1+=1;}
            if d.source==Source::ModelStatement {self.model_statement_top1+=1;}
            if expected!=Some(i) && c.eligible(i,task,true) {self.incorrect_but_eligible_top1+=1;}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct ResultQuality { method:Method, total:Counts, by_cohort:Vec<(Cohort,Counts)> }
fn quality(c:&Corpus,method:Method,ranks:&[Vec<usize>])->Result<ResultQuality,String> {
    require(ranks.len()==TASKS,"Missing query results")?;
    let mut total=Counts::default();
    let mut groups=vec![Counts::default();COHORTS.len()];
    for (task,ranked) in ranks.iter().enumerate() {
        require(ranked.len()<=K && ranked.iter().all(|&i|i<c.docs.len()),"Invalid candidate list")?;
        require(ranked.iter().copied().collect::<BTreeSet<_>>().len()==ranked.len(),"Duplicate document ID")?;
        total.observe(c,task,ranked);
        groups[task/4].observe(c,task,ranked);
    }
    Ok(ResultQuality{method,total,by_cohort:COHORTS.iter().copied().zip(groups).collect()})
}

#[derive(Clone, Debug, Serialize)]
struct MethodReport {
    quality:ResultQuality,
    query_p50_ms:f64,
    query_p95_ms:f64,
    measured_queries:usize,
}
fn percentile(samples:&mut [f64],p:usize)->f64 {
    samples.sort_by(f64::total_cmp);
    let at=(samples.len()*p).div_ceil(100).saturating_sub(1);
    samples[at]
}
fn measure(c:&Corpus,repetitions:usize)->Result<(Vec<MethodReport>,Vec<Vec<Vec<usize>>>),String> {
    let mut ranks=Vec::new();
    for &method in METHODS {
        // Warm each method for each query; also capture deterministic output.
        ranks.push((0..TASKS).map(|t|c.rank(method,t)).collect::<Result<Vec<_>,_>>()?);
    }
    let mut times=vec![Vec::<f64>::new();METHODS.len()];
    for rep in 0..repetitions {
        for t in 0..TASKS {
            // Rotate order to avoid giving one method the first position.
            for j in 0..METHODS.len() {
                let i=(j+t+rep)%METHODS.len();
                let start=Instant::now();
                let out=black_box(c.rank(METHODS[i],t)?);
                times[i].push(start.elapsed().as_secs_f64()*1000.);
                require(out==ranks[i][t],"Timed retrieval changed results")?;
            }
        }
    }
    let reports=METHODS.iter().enumerate().map(|(i,&method)|Ok(MethodReport{
        quality:quality(c,method,&ranks[i])?,
        query_p50_ms:percentile(&mut times[i],50),
        query_p95_ms:percentile(&mut times[i],95),
        measured_queries:times[i].len(),
    })).collect::<Result<Vec<_>,String>>()?;
    Ok((reports,ranks))
}

#[derive(Clone, Debug, Serialize)]
struct CheckpointReport {
    year:u32,
    version:u32,
    noise:usize,
    documents:usize,
    tokens:usize,
    relations:usize,
    repeated_reference_records:usize,
    ingestion_ms:f64,
    save_ms:f64,
    load_ms:f64,
    tme_bytes:u64,
    flat_catalog_json_bytes:usize,
    reload_equivalent:bool,
    methods:Vec<MethodReport>,
}
fn report_checkpoint(c:&mut Corpus,ingestion_ms:f64,repetitions:usize)->Result<CheckpointReport,String> {
    let before=serde_json::to_vec(&c.memory).map_err(|e|e.to_string())?;
    let (methods,rankings)=measure(c,repetitions)?;
    require(before==serde_json::to_vec(&c.memory).map_err(|e|e.to_string())?,"Retrieval changed state")?;
    drop(before);
    let dir=tempfile::tempdir().map_err(|e|e.to_string())?;
    let path=dir.path().join(format!("{STATE_ID}.tme"));
    let start=Instant::now();
    state_container::create(&path,STATE_ID,SERIAL,&c.memory).map_err(|e|e.to_string())?;
    let save_ms=start.elapsed().as_secs_f64()*1000.;
    let start=Instant::now();
    let restored=state_container::load(&path,STATE_ID,SERIAL).map_err(|e|e.to_string())?;
    let load_ms=start.elapsed().as_secs_f64()*1000.;
    // Complete serialization equality, not only the number of tokens.
    require(serde_json::to_vec(&restored).map_err(|e|e.to_string())?
        ==serde_json::to_vec(&c.memory).map_err(|e|e.to_string())?,"Reload changed state")?;
    c.memory=restored;
    // Catalog is separately supplied in this research wrapper, not claimed
    // to be present in TME persistence. Verify the actual graph results.
    for (i,&method) in METHODS.iter().enumerate() {
        let ranks=(0..TASKS).map(|t|c.rank(method,t)).collect::<Result<Vec<_>,_>>()?;
        require(ranks==rankings[i],"Reload changed exact candidate order")?;
    }
    let unique=c.docs.iter().map(|d|d.reference.as_str()).collect::<BTreeSet<_>>().len();
    Ok(CheckpointReport{
        year:c.year,version:c.version,noise:c.noise,documents:c.docs.len(),
        tokens:c.memory.states.len(),relations:c.memory.relations.len(),
        repeated_reference_records:c.docs.len()-unique,ingestion_ms,save_ms,load_ms,
        tme_bytes:std::fs::metadata(&path).map_err(|e|e.to_string())?.len(),
        flat_catalog_json_bytes:serde_json::to_vec(&c.docs).map_err(|e|e.to_string())?.len(),
        reload_equivalent:true,methods,
    })
}

#[derive(Serialize)]
struct SeedReport { seed:u64, checkpoints:Vec<CheckpointReport> }
fn main()->Result<(),Box<dyn std::error::Error>> {
    if std::env::args().skip(1).any(|s|s=="--recovery") { return review::recovery_cli(); }
    if std::env::args().skip(1).any(|s|s=="--adversarial") { return review::adversarial_cli(); }
    if std::env::args().skip(1).any(|s|s=="--integrated") { return review::integrated_cli(); }
    if std::env::args().skip(1).any(|s|s=="--review") { return review::run_cli(); }
    let quick=std::env::args().skip(1).any(|s|s=="--quick");
    let checkpoints:Vec<(u32,usize)>=if quick {
        vec![(0,64),(1,256),(5,1024),(20,4096)]
    } else {CHECKPOINTS.to_vec()};
    let seeds=if quick {&SEEDS[..1]} else {SEEDS};
    let mut reports=Vec::new();
    for &seed in seeds {
        let mut c=Corpus::new(seed)?;
        let mut points=Vec::new();
        for &(year,count) in &checkpoints {
            let start=Instant::now();
            c.advance(year,count)?;
            let build=start.elapsed().as_secs_f64()*1000.;
            eprintln!("Seed {seed}, year {year}, documents {}: measuring",c.docs.len());
            points.push(report_checkpoint(&mut c,build,if quick {1} else {3})?);
        }
        reports.push(SeedReport{seed,checkpoints:points});
    }
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({
        "schema":"tme.noise.scaling.v1","scope":"synthetic embeddings and metadata; actual TME graph retrieval and exact cosine baselines",
        "dimensions":DIMS,"tasks_per_checkpoint":TASKS,"top_k":K,"quick":quick,"runs":reports,
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn small()->Corpus {
        let mut c=Corpus::new(17).unwrap();
        c.advance(0,0).unwrap();
        c
    }
    #[test]
    fn no_future_documents_and_versions_accumulate() {
        let mut c=small();
        let old=c.docs.len();
        let ids=c.expected.clone();
        c.advance(1,32).unwrap();
        assert!(c.docs.len()>old);
        assert!(c.docs[..old].iter().all(|d|d.available_year==0));
        assert!(c.docs[old..].iter().all(|d|d.available_year==1));
        assert!(ids[..POSITIVE].iter().zip(&c.expected).all(|(a,b)|a!=b));
        assert!(c.docs.iter().map(|d|d.reference.as_str()).collect::<BTreeSet<_>>().len()<c.docs.len());
    }
    #[test]
    fn missing_link_and_unknown_context_are_distinct() {
        let c=small();
        let indirect=4;
        let missing=8;
        assert_eq!(c.rank(Method::GraphGuarded,indirect).unwrap().first().copied(),c.expected[indirect]);
        assert!(!c.rank(Method::MetadataStrict,indirect).unwrap().contains(&c.expected[indirect].unwrap()));
        assert!(c.rank(Method::GraphGuarded,missing).unwrap().is_empty());
        assert_eq!(c.rank(Method::Hybrid,missing).unwrap().first().copied(),c.expected[missing]);
    }
    #[test]
    fn misleading_verified_label_is_not_ground_truth() {
        let c=small();
        let task=12;
        let rank=c.rank(Method::GraphGuarded,task).unwrap();
        assert_ne!(rank.first().copied(),c.expected[task]);
        assert!(c.eligible(rank[0],task,true));
        let other=16;
        assert_eq!(c.rank(Method::GraphGuarded,other).unwrap().first().copied(),c.expected[other]);
        assert_ne!(c.rank(Method::MetadataStrict,other).unwrap().first().copied(),c.expected[other]);
    }
    #[test]
    fn no_answer_controls_and_guard_source_filters() {
        let mut c=small();
        c.advance(1,0).unwrap();
        for task in POSITIVE..TASKS {
            assert!(c.rank(Method::MetadataStrict,task).unwrap().is_empty());
            assert!(c.rank(Method::GraphGuarded,task).unwrap().is_empty());
            assert!(c.rank(Method::Hybrid,task).unwrap().is_empty());
            assert!(!c.rank(Method::GraphRaw,task).unwrap().is_empty());
        }
        for task in 0..TASKS {
            for m in [Method::ReachableCosine,Method::GraphGuarded,Method::Hybrid,Method::MetadataPermissive] {
                assert!(c.rank(m,task).unwrap().iter().all(|&i|c.eligible(i,task,true)));
            }
        }
    }
    #[test]
    fn exact_cosine_baseline_agrees_with_full_sort() {
        let mut c=small();c.advance(1,64).unwrap();
        for task in 0..TASKS {
            let q=normalized(&c.queries[task]);
            for filter in [None,Some(false),Some(true)] {
                let mut all:Vec<_>=c.docs.iter().enumerate()
                    .filter(|(i,_)|filter.is_none_or(|allow|c.eligible(*i,task,allow)))
                    .map(|(i,d)|(i,q.iter().zip(&d.unit).map(|(a,b)|a*b).sum::<f32>())).collect();
                all.sort_by(|(a,sa),(b,sb)|sb.total_cmp(sa).then_with(||c.docs[*a].id.cmp(&c.docs[*b].id)));
                let expected=all.into_iter().take(K).map(|(i,_)|i).collect::<Vec<_>>();
                assert_eq!(c.flat(task,filter),expected);
            }
        }
    }
    #[test]
    fn retrieval_is_read_only_and_rankings_survive_save_load() {
        let mut c=small();c.advance(1,64).unwrap();
        let before=serde_json::to_vec(&c.memory).unwrap();
        let ranks=METHODS.iter().map(|&m|(0..TASKS).map(|t|c.rank(m,t).unwrap()).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(before,serde_json::to_vec(&c.memory).unwrap());
        let report=report_checkpoint(&mut c,0.,1).unwrap();
        assert!(report.reload_equivalent);
        for (i,&m) in METHODS.iter().enumerate() {
            for t in 0..TASKS {assert_eq!(ranks[i][t],c.rank(m,t).unwrap());}
        }
        assert_eq!(before,serde_json::to_vec(&c.memory).unwrap());
    }
    #[test]
    fn counts_keep_unanswerable_separate_from_wrong_or_missing_answers() {
        let c=small();
        let ranks=(0..TASKS).map(|t|c.rank(Method::Hybrid,t).unwrap()).collect::<Vec<_>>();
        let q=quality(&c,Method::Hybrid,&ranks).unwrap().total;
        assert_eq!(q.answerable,POSITIVE);
        assert_eq!(q.unanswerable,TASKS-POSITIVE);
        assert_eq!(q.answerable,q.top1+q.false_top1+q.missed_answerable);
        assert_eq!(q.unanswerable,q.abstained_unanswerable+q.false_unanswerable);
        assert!(q.incorrect_but_eligible_top1>0);
    }
}
