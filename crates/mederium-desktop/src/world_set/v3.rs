//! Portable definitions and opt-in resident memory, without placement.
use super::*;
use crate::resident_transfer::{
    initial_memory::Placement, AssessmentKind, AssessmentOrigin, H1Snapshot,
};
use mederium_domain::{
    configuration::{Definition, World, WorldId},
    memory::MemoryUnits,
};
use std::collections::BTreeSet;

pub(super) const CURRENT: ArchiveFormat = ArchiveFormat {
    version: 3,
    scope: "selected-definitions",
    entry_limit: limit,
    max_entries: 2 + WORLD_LIMIT + PLACE_LIMIT + 3 * RESIDENT_LIMIT,
    longest_path: "residents/00000000-0000-0000-0000-000000000000/memory.json".len(),
};
pub(crate) const WORLD_LIMIT: usize = 64;
pub(crate) const MEMORY_LIMIT: usize = 24 * 1024 * 1024;
const INDEX: &str = "definitions.json";

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Selection {
    pub definitions: BTreeSet<String>,
    pub memory: BTreeSet<String>,
}

impl Selection {
    pub(crate) fn validate(&self, items: &[Item]) -> Result<(), Error> {
        let by_key: BTreeMap<_, _> = items.iter().map(|item| (item.key.as_str(), item)).collect();
        if self.definitions.is_empty()
            || self
                .definitions
                .iter()
                .any(|key| !by_key.contains_key(key.as_str()))
            || self.memory.iter().any(|key| {
                !self.definitions.contains(key)
                    || !by_key.get(key.as_str()).is_some_and(|item| item.has_memory)
            })
        {
            return Err(Error::InvalidInput);
        }
        if items.iter().any(|item| {
            self.definitions.contains(&item.key)
                && item
                    .parent
                    .as_ref()
                    .is_some_and(|key| !self.definitions.contains(key))
        }) {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Item {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub parent: Option<String>,
    pub has_memory: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Kind {
    World,
    Place,
    Resident,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    worlds: Vec<WorldEntry>,
    places: Vec<PlaceEntry>,
    residents: Vec<ResidentEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WorldEntry {
    pub key: String,
    pub name: String,
    pub interval_seconds: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlaceEntry {
    pub key: String,
    pub name: String,
    pub world: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ResidentEntry {
    pub key: String,
    pub name: String,
    pub has_icon: bool,
    pub has_memory: bool,
    pub profile: Profile,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Profile {
    pub values: InitialProfile,
    pub stamina_origin: Option<AssessmentOrigin>,
    pub trait_origin: Option<AssessmentOrigin>,
}

impl Profile {
    fn validate(&self, soul: &str) -> Result<(), Error> {
        self.values.validate(soul)?;
        let hash = Sha256::digest(soul.as_bytes()).into();
        match (&self.values.stamina, &self.stamina_origin) {
            (
                Stamina::Assessed {
                    evaluation_version, ..
                },
                Some(origin),
            ) if origin.version() == evaluation_version => {
                origin.validate_soul(&hash, AssessmentKind::Stamina)?;
            }
            (Stamina::Unassessed, None) => {}
            _ => return Err(Error::InvalidInput),
        }
        match (&self.values.memory, &self.trait_origin) {
            (
                MemoryCapacity::Assessed {
                    evaluation_version, ..
                },
                Some(origin),
            ) if origin.version() == evaluation_version => {
                origin.validate_soul(&hash, AssessmentKind::MemoryTraits)?;
            }
            (MemoryCapacity::Provisional, None) => {}
            _ => return Err(Error::InvalidInput),
        }
        Ok(())
    }

    pub(crate) fn long_capacity(&self) -> Result<MemoryUnits, Error> {
        let level = match &self.values.memory {
            MemoryCapacity::Provisional => PROVISIONAL_MEMORY_LEVEL,
            MemoryCapacity::Assessed { long, .. } => long.level,
        };
        Ok(MemoryLevel::try_from(level)?.long_capacity())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Memory {
    pub owner: String,
    pub experience: H1Snapshot,
    pub initial: Option<Placement>,
}

impl Memory {
    pub(crate) fn has_content(&self) -> bool {
        self.initial.is_some()
            || !self.experience.canonical.is_empty()
            || self.experience.high_water > 0
    }

    fn validate(&self, owner: &str, profile: &Profile) -> Result<(), Error> {
        if self.owner != owner || !self.has_content() {
            return Err(Error::InvalidInput);
        }
        let capacity = profile.long_capacity()?;
        if let Some(initial) = &self.initial {
            let static_receipts = [
                profile.stamina_origin.as_ref(),
                profile.trait_origin.as_ref(),
            ]
            .into_iter()
            .flatten()
            .filter_map(AssessmentOrigin::world_set_receipt);
            for receipt in static_receipts {
                if !initial.seed.origin().same_world_set_acceptance(receipt) {
                    return Err(Error::Conflict);
                }
            }
            self.experience.validate_with_initial(capacity)?;
            crate::generation2::initial_memory_storage::InitialMemory::from_portable(
                initial.seed.origin().clone(),
                initial.seed.body().to_owned(),
            )?;
            initial.compose(&self.experience, capacity)?;
        } else {
            self.experience.validate(capacity)?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Package {
    pub id: String,
    pub worlds: Vec<(WorldEntry, String)>,
    pub places: Vec<(PlaceEntry, String)>,
    pub residents: Vec<(ResidentEntry, ResidentBody, Option<Memory>)>,
}

pub(crate) struct Checked {
    pub package: Package,
    pub fingerprint: String,
}

impl Package {
    pub(crate) fn items(&self) -> Vec<Item> {
        self.worlds
            .iter()
            .map(|(x, _)| Item {
                key: x.key.clone(),
                name: x.name.clone(),
                kind: Kind::World,
                parent: None,
                has_memory: false,
            })
            .chain(self.places.iter().map(|(x, _)| Item {
                key: x.key.clone(),
                name: x.name.clone(),
                kind: Kind::Place,
                parent: Some(x.world.clone()),
                has_memory: false,
            }))
            .chain(self.residents.iter().map(|(x, _, _)| Item {
                key: x.key.clone(),
                name: x.name.clone(),
                kind: Kind::Resident,
                parent: None,
                has_memory: x.has_memory,
            }))
            .collect()
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if !canonical_key(&self.id)
            || WorldId::parse(&self.id).is_err()
            || self.worlds.len() > WORLD_LIMIT
            || self.places.len() > PLACE_LIMIT
            || self.residents.len() > RESIDENT_LIMIT
            || self.worlds.len() + self.places.len() + self.residents.len() == 0
        {
            return Err(Error::InvalidInput);
        }
        let mut keys = HashSet::new();
        for item in self.items() {
            if !canonical_key(&item.key)
                || item.key == Uuid::nil().to_string()
                || !keys.insert(item.key)
                || item
                    .parent
                    .as_ref()
                    .is_some_and(|parent| !self.worlds.iter().any(|(x, _)| &x.key == parent))
            {
                return Err(Error::InvalidInput);
            }
        }
        for (world, _) in &self.worlds {
            World {
                id: WorldId::parse("00000000-0000-4000-8000-000000000001")?,
                definition: Definition {
                    name: world.name.clone(),
                    markdown: String::new(),
                    revision: 0,
                },
                interval_seconds: world.interval_seconds,
            }
            .validate()?;
        }
        for (place, _) in &self.places {
            Definition {
                name: place.name.clone(),
                markdown: String::new(),
                revision: 0,
            }
            .validate()?;
        }
        for (resident, body, memory) in &self.residents {
            validate_definition(&resident.name, &body.soul)?;
            resident.profile.validate(&body.soul)?;
            if resident.has_icon != body.icon.is_some() || resident.has_memory != memory.is_some() {
                return Err(Error::InvalidInput);
            }
            if let Some(memory) = memory {
                memory.validate(&resident.key, &resident.profile)?;
            }
        }
        Ok(())
    }
}

fn limit(path: &str) -> Option<usize> {
    if matches!(path, MANIFEST | INDEX) {
        return Some(JSON_LIMIT);
    }
    let (dir, rest) = path.split_once('/')?;
    let (key, file) = rest.split_once('/')?;
    if !canonical_key(key) {
        return None;
    }
    match (dir, file) {
        ("worlds", "WORLD.txt") | ("places", "PLACE.txt") | ("residents", "SOUL.txt") => {
            Some(BODY_LIMIT)
        }
        ("residents", "icon.png") => Some(ICON_LIMIT),
        ("residents", "memory.json") => Some(MEMORY_LIMIT),
        _ => None,
    }
}

pub(crate) fn encode(package: &Package) -> Result<Vec<u8>, Error> {
    package.validate()?;
    #[derive(Serialize)]
    struct Entries<'a> {
        worlds: Vec<&'a WorldEntry>,
        places: Vec<&'a PlaceEntry>,
        residents: Vec<&'a ResidentEntry>,
    }
    let index = Entries {
        worlds: package.worlds.iter().map(|(entry, _)| entry).collect(),
        places: package.places.iter().map(|(entry, _)| entry).collect(),
        residents: package
            .residents
            .iter()
            .map(|(entry, _, _)| entry)
            .collect(),
    };
    let mut files = BTreeMap::from([(INDEX.into(), serde_json::to_vec(&index).map_err(invalid)?)]);
    for (entry, body) in &package.worlds {
        files.insert(
            format!("worlds/{}/WORLD.txt", entry.key),
            body.as_bytes().to_vec(),
        );
    }
    for (entry, body) in &package.places {
        files.insert(
            format!("places/{}/PLACE.txt", entry.key),
            body.as_bytes().to_vec(),
        );
    }
    let mut total = files.values().map(Vec::len).sum::<usize>();
    for (entry, body, memory) in &package.residents {
        let prefix = format!("residents/{}", entry.key);
        total += body.soul.len();
        files.insert(format!("{prefix}/SOUL.txt"), body.soul.as_bytes().to_vec());
        if let Some(icon) = &body.icon {
            let icon = normalize_definition_icon(icon)?;
            total += icon.len();
            files.insert(format!("{prefix}/icon.png"), icon);
        }
        if let Some(memory) = memory {
            let bytes = serde_json::to_vec(memory).map_err(invalid)?;
            total += bytes.len();
            files.insert(format!("{prefix}/memory.json"), bytes);
        }
        if total > FILE_LIMIT {
            return Err(Error::InvalidInput);
        }
    }
    encode_archive(&package.id, files, &CURRENT)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Checked, Error> {
    let (id, fingerprint, mut files) = checked_entries(bytes, &CURRENT)?;
    let index: Index = serde_json::from_slice(&take(&mut files, INDEX)?).map_err(invalid)?;
    let mut package = Package {
        id,
        ..Package::default()
    };
    for entry in index.worlds {
        let body = take_text(&mut files, &format!("worlds/{}/WORLD.txt", entry.key))?;
        package.worlds.push((entry, body));
    }
    for entry in index.places {
        let body = take_text(&mut files, &format!("places/{}/PLACE.txt", entry.key))?;
        package.places.push((entry, body));
    }
    for entry in index.residents {
        let prefix = format!("residents/{}", entry.key);
        let soul = take_text(&mut files, &format!("{prefix}/SOUL.txt"))?;
        let icon = entry
            .has_icon
            .then(|| {
                take(&mut files, &format!("{prefix}/icon.png"))
                    .and_then(|bytes| normalize_definition_icon(&bytes))
            })
            .transpose()?;
        let memory = entry
            .has_memory
            .then(|| {
                serde_json::from_slice(&take(&mut files, &format!("{prefix}/memory.json"))?)
                    .map_err(invalid)
            })
            .transpose()?;
        package
            .residents
            .push((entry, ResidentBody { soul, icon }, memory));
    }
    if !files.is_empty() {
        return Err(Error::InvalidInput);
    }
    package.validate()?;
    Ok(Checked {
        package,
        fingerprint,
    })
}
