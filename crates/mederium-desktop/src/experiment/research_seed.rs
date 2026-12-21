//! Validates a single synthetic artifact without access to a product store.
use super::{valid_definition_text, Definitions, Error};
use mederium_domain::{
    memory::{MemoryLevel, MemoryUnits, MEMORY_CAPACITY_TABLE_VERSION},
    resources::{
        activity::{Activity, ActivityKind},
        energy::StaminaLevel,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub(super) const LIMIT: usize = 512 * 1024;
pub(super) const SCHEMA: &str = "mederium-research-seed-v1";
pub(super) const CAPABILITY: &str = "mederium-research-install-only-v1";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Envelope {
    kind: String,
    adapter: String,
    schema: String,
    version: u32,
    capability: String,
    pub(super) artifact: Artifact,
    provenance: Provenance,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Artifact {
    pub(super) id: Uuid,
    size: usize,
    pub(super) sha256: String,
    media_type: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Provenance {
    id: Uuid,
    source_kind: String,
    created_by: String,
    method: String,
    method_version: u32,
    source_ids: Vec<Uuid>,
    transforms: Vec<String>,
    scope: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct State {
    pub(super) contract: String,
    pub(super) definitions: Definitions,
    pub(super) coordinate: u32,
    pub(super) participant_order: Vec<Uuid>,
    pub(super) capacity_table: String,
    pub(super) residents: Vec<Resident>,
    pub(super) sources: Vec<Source>,
    pub(super) public_history: Vec<PublicEvent>,
    pub(super) clock: Clock,
    pub(super) random: Random,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Resident {
    pub(super) agent_id: Uuid,
    pub(super) ability_origin: String,
    pub(super) stamina: u8,
    pub(super) short_level: u8,
    pub(super) long_level: u8,
    pub(super) short_capacity: u64,
    pub(super) long_capacity: u64,
    pub(super) vigor: i64,
    pub(super) activity: Option<Active>,
    pub(super) frontier: u32,
    pub(super) memory_revision: u32,
    pub(super) short: Vec<Experience>,
    pub(super) long: Option<LongMemory>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Active {
    pub(super) text: String,
    pub(super) kind: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Experience {
    pub(super) turn: u32,
    pub(super) text: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LongMemory {
    pub(super) text: String,
    pub(super) sources: Vec<Uuid>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Source {
    pub(super) id: Uuid,
    pub(super) agent_id: Uuid,
    pub(super) turn: u32,
    pub(super) text: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PublicEvent {
    pub(super) turn: u32,
    pub(super) agent_id: Uuid,
    pub(super) text: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Clock {
    pub(super) utc_millis: u64,
    pub(super) monotonic_millis: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Random {
    pub(super) algorithm: String,
    pub(super) seed: u64,
    pub(super) position: u64,
}

pub(super) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn require(condition: bool) -> Result<(), Error> {
    condition.then_some(()).ok_or(Error::InvalidInput)
}

fn text(value: &str, max: usize) -> bool {
    value.len() <= max && valid_definition_text(value)
}

pub(super) fn canonical<T: Serialize>(value: &T) -> Result<Vec<u8>, Error> {
    let ordered = serde_json::to_value(value).map_err(|_| Error::InvalidInput)?;
    serde_json::to_vec(&ordered).map_err(|_| Error::InvalidInput)
}

impl Envelope {
    pub(super) fn validate(&self) -> Result<(), Error> {
        let p = &self.provenance;
        require(
            self.kind == "researchSeed"
                && self.adapter == "mederium"
                && self.schema == SCHEMA
                && self.version == 1
                && self.capability == CAPABILITY
                && !self.artifact.id.is_nil()
                && (1..=LIMIT).contains(&self.artifact.size)
                && self.artifact.media_type == "application/json"
                && self.artifact.sha256.len() == 64
                && self
                    .artifact
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && !p.id.is_nil()
                && p.id != self.artifact.id
                && p.source_kind == "synthetic"
                && p.created_by == "fixture"
                && p.scope == "isolatedOffline"
                && p.method_version == 1
                && text(&p.method, 128)
                && p.source_ids.len() <= 1024
                && p.source_ids.iter().all(|id| !id.is_nil())
                && p.source_ids.iter().collect::<HashSet<_>>().len() == p.source_ids.len()
                && p.transforms.len() <= 8
                && p.transforms.iter().all(|s| text(s, 128)),
        )
    }

    pub(super) fn verify(&self, bytes: &[u8]) -> Result<Value, Error> {
        let state = self.verified_state(bytes)?;
        serde_json::to_value(state).map_err(|_| Error::InvalidInput)
    }

    pub(super) fn verified_state(&self, bytes: &[u8]) -> Result<State, Error> {
        self.validate()?;
        require(bytes.len() == self.artifact.size && hash(bytes) == self.artifact.sha256)?;
        let value = checked_state(bytes)?;
        let state: State =
            serde_json::from_value(value).map_err(|_| Error::InvalidInput)?;
        require(
            state
                .sources
                .iter()
                .map(|s| s.id)
                .eq(self.provenance.source_ids.iter().copied()),
        )?;
        Ok(state)
    }
}
fn checked_state(raw: &[u8]) -> Result<Value, Error> {
    require((1..=LIMIT).contains(&raw.len()))?;
    let body = raw.strip_suffix(b"\n").unwrap_or(raw);
    let value: Value = serde_json::from_slice(body).map_err(|_| Error::InvalidInput)?;
    // The typed schema has a fixed depth; exact canonical bytes reject duplicate keys
    // as well as alternate encodings, even inside the reused definition DTO.
    require(canonical(&value)? == body)?;
    let state: State = serde_json::from_value(value.clone()).map_err(|_| Error::InvalidInput)?;
    require(serde_json::to_value(&state).map_err(|_| Error::InvalidInput)? == value)?;
    state.validate()?;
    Ok(value)
}

impl State {
    fn validate(self) -> Result<(), Error> {
        let total = self
            .residents
            .iter()
            .try_fold(self.sources.len(), |n, r| {
                n.checked_add(r.short.len())?
                    .checked_add(r.long.as_ref().map_or(0, |l| l.sources.len()))
            })
            .and_then(|n| n.checked_add(self.public_history.len()));
        require(
            self.contract == SCHEMA
                && self.coordinate <= 1_000_000
                && self.capacity_table == MEMORY_CAPACITY_TABLE_VERSION
                && self.clock.utc_millis <= 253_402_300_799_999
                && self.clock.monotonic_millis <= 9_007_199_254_740_991
                && self.random.algorithm == "fixture-u64-v1"
                && self.random.seed <= 9_007_199_254_740_991
                && self.random.position <= 1_000_000
                && self.sources.len() <= 1024
                && self.public_history.len() <= 1024
                && total.is_some_and(|n| n <= 4096),
        )?;
        let definitions = self.definitions.validated()?;
        let agents: HashSet<Uuid> = definitions
            .agents
            .iter()
            .map(|a| Uuid::parse_str(&a.id))
            .collect::<Result<_, _>>()
            .map_err(|_| Error::InvalidInput)?;
        let scene_ids = [
            Uuid::parse_str(&definitions.world.id).map_err(|_| Error::InvalidInput)?,
            Uuid::parse_str(&definitions.place.id).map_err(|_| Error::InvalidInput)?,
        ];
        let subjects: HashSet<_> = self.residents.iter().map(|a| a.agent_id).collect();
        let participants: HashSet<_> = self.participant_order.iter().copied().collect();
        require(
            subjects == agents
                && subjects.len() == self.residents.len()
                && !participants.is_empty()
                && participants.is_subset(&agents)
                && participants.len() == self.participant_order.len()
                && scene_ids[0] != scene_ids[1]
                && scene_ids.iter().all(|id| !agents.contains(id)),
        )?;
        let mut sources = HashMap::new();
        for source in &self.sources {
            require(
                !source.id.is_nil()
                    && !agents.contains(&source.id)
                    && !scene_ids.contains(&source.id)
                    && agents.contains(&source.agent_id)
                    && (1..=self.coordinate).contains(&source.turn)
                    && text(&source.text, 4096)
                    && sources.insert(source.id, source).is_none(),
            )?;
        }
        let mut last = 0;
        let mut public = HashSet::new();
        for event in &self.public_history {
            require(
                (1..=self.coordinate).contains(&event.turn)
                    && event.turn >= last
                    && agents.contains(&event.agent_id)
                    && text(&event.text, 4096)
                    && public.insert((event.turn, event.agent_id, event.text.as_str())),
            )?;
            last = event.turn;
        }
        for resident in &self.residents {
            resident.validate(self.coordinate, &sources)?;
        }
        Ok(())
    }
}
impl Resident {
    fn validate(&self, coordinate: u32, sources: &HashMap<Uuid, &Source>) -> Result<(), Error> {
        let stamina = StaminaLevel::new(self.stamina)?;
        let short = MemoryLevel::try_from(self.short_level)?
            .short_capacity()
            .get();
        let long = MemoryLevel::try_from(self.long_level)?
            .long_capacity()
            .get();
        require(
            self.ability_origin == "researchAssigned"
                && self.short_capacity == short
                && self.long_capacity == long
                && (0..=stamina.capacity()).contains(&self.vigor)
                && self.frontier <= coordinate
                && self.memory_revision <= coordinate
                && self.short.len() <= 1024,
        )?;
        if let Some(active) = &self.activity {
            require(text(&active.text, 4096))?;
            let kind = match active.kind.as_str() {
                "normal" => ActivityKind::Normal,
                "rest" => ActivityKind::Rest,
                "maintenance" => ActivityKind::Maintenance,
                _ => return Err(Error::InvalidInput),
            };
            Activity::new(active.text.clone(), kind)?;
        }
        let mut previous = self.frontier;
        let mut units = 0u64;
        for experience in &self.short {
            require(
                experience.turn > previous
                    && experience.turn <= coordinate
                    && text(&experience.text, 4096),
            )?;
            previous = experience.turn;
            units = units
                .checked_add(MemoryUnits::from_text(&experience.text).get())
                .ok_or(Error::InvalidInput)?;
        }
        require(units <= short)?;
        match &self.long {
            None => require(self.memory_revision == 0 && self.frontier == 0),
            Some(memory) => require(
                self.memory_revision > 0
                    && self.frontier > 0
                    && text(&memory.text, 32_000)
                    && MemoryUnits::from_text(&memory.text).get() <= long
                    && !memory.sources.is_empty()
                    && memory.sources.len() <= 1024
                    && memory.sources.iter().collect::<HashSet<_>>().len() == memory.sources.len()
                    && memory.sources.iter().all(|id| {
                        sources
                            .get(id)
                            .is_some_and(|s| s.agent_id == self.agent_id && s.turn <= self.frontier)
                    }),
            ),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &[u8] =
        include_bytes!("../../../../scripts/experiment_harness/fixtures/research-seed-v1.json");
    #[test]
    fn research_shared_validation_vectors() {
        let manifest = include_str!(
            "../../../../scripts/experiment_harness/fixtures/research-envelope-v1.json"
        );
        let cases: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../scripts/experiment_harness/fixtures/research-validation-vectors-v1.json"
        ))
        .unwrap();
        for case in cases {
            let mut env: Value = serde_json::from_str(manifest).unwrap();
            let mut state: Value = serde_json::from_slice(GOOD).unwrap();
            let bytes = match case["artifact"].as_str() {
                Some("twoSources") => {
                    let mut source = state["sources"][0].clone();
                    source["id"] = serde_json::json!("00000000-0000-4000-8000-000000000007");
                    state["sources"].as_array_mut().unwrap().push(source);
                    canonical(&state).unwrap()
                }
                Some("noSources") => {
                    state["sources"] = serde_json::json!([]);
                    let resident = &mut state["residents"][0];
                    resident["long"] = Value::Null;
                    resident["frontier"] = serde_json::json!(0);
                    resident["memoryRevision"] = serde_json::json!(0);
                    canonical(&state).unwrap()
                }
                Some("invalidUtf8") => vec![0xff],
                Some("loneSurrogate") => br#"{"contract":"\ud800"}"#.to_vec(),
                None => GOOD.to_vec(),
                Some(unknown) => panic!("unexpected artifact variant {unknown}"),
            };
            env["artifact"]["size"] = serde_json::json!(bytes.len());
            env["artifact"]["sha256"] = serde_json::json!(hash(&bytes));
            if let Some(ids) = case.get("sourceIds") {
                env["provenance"]["sourceIds"] = ids.clone();
            }
            if let Some(version) = case.get("version") {
                env["version"] = version.clone();
            }
            let mut wire = serde_json::to_string(&env).unwrap();
            if let Some(method) = case["methodJson"].as_str() {
                // Insert the wire token unchanged, including invalid escaped surrogates.
                wire = wire.replace(r#""deterministic fixture""#, method);
            }
            let result = serde_json::from_str::<Envelope>(&wire)
                .map_err(|_| Error::InvalidInput)
                .and_then(|envelope| envelope.verify(&bytes));
            assert_eq!(
                result.is_ok(),
                case["accept"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn research_envelope_matches_shared_bytes_and_scope() {
        let raw = include_bytes!(
            "../../../../scripts/experiment_harness/fixtures/research-envelope-v1.json"
        );
        let mut envelope: Envelope = serde_json::from_slice(raw).unwrap();
        assert!(envelope.verify(GOOD).is_ok());
        assert!(envelope.verify(&GOOD[1..]).is_err());
        envelope.provenance.scope = "live".into();
        assert!(envelope.verify(GOOD).is_err());
    }
    #[test]
    fn research_state_refuses_cross_boundary_references_and_invalid_bytes() {
        let state = checked_state(GOOD).unwrap();
        let mut bad = state.clone();
        let scene_id = bad["definitions"]["world"]["id"].clone();
        bad["sources"][0]["id"] = scene_id.clone();
        bad["residents"][0]["long"]["sources"][0] = scene_id;
        assert!(checked_state(&canonical(&bad).unwrap()).is_err());

        let mut bad = state.clone();
        bad["residents"][0]["long"]["sources"][0] =
            serde_json::json!("ffffffff-ffff-4fff-8fff-ffffffffffff");
        assert!(checked_state(&canonical(&bad).unwrap()).is_err());

        let mut bad = state;
        bad["residents"][0]["short"][0]["text"] = serde_json::json!("authorization: synthetic");
        assert!(checked_state(&canonical(&bad).unwrap()).is_err());
        assert!(checked_state(&vec![b'A'; LIMIT + 1]).is_err());
        assert!(checked_state(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn research_state_accepts_common_vector_and_rejects_tampering() {
        let state = checked_state(GOOD.strip_suffix(b"\n").unwrap()).unwrap();
        for (field, value) in [
            ("frontier", serde_json::json!(387)),
            ("vigor", serde_json::json!(i64::MAX)),
            ("shortCapacity", serde_json::json!(1)),
            ("abilityOrigin", serde_json::json!("Assessed")),
            ("execution", serde_json::json!("forbidden")),
        ] {
            let mut bad = state.clone();
            bad["residents"][0][field] = value;
            assert!(
                checked_state(&serde_json::to_vec(&bad).unwrap()).is_err(),
                "{field}"
            );
        }
        let duplicate = format!(
            "{{\"coordinate\":0,{}",
            &std::str::from_utf8(GOOD).unwrap()[1..].trim_end()
        );
        assert!(checked_state(duplicate.as_bytes()).is_err());
    }
}

#[cfg(test)]
pub(crate) fn prototype_validate(state: &State) -> Result<(), Error> {
    let bytes = canonical(state)?;
    crate::experiment::research_seed::checked_state(&bytes).map(|_| ())
}
