//! Bundled sample definitions use the same v3 codec as a selected file.
use super::{v3, InitialProfile, MemoryCapacity, ResidentBody, Stamina};
use mederium_domain::Error;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    sample_id: String,
    package_id: String,
    name: String,
    places: Vec<SampleEntry>,
    residents: Vec<SampleEntry>,
}

#[derive(Deserialize)]
struct SampleEntry {
    key: String,
    name: String,
}

macro_rules! body {
    ($sample:literal, $file:literal) => {
        include_str!(concat!(
            "../../../../examples/world-sets/",
            $sample,
            "/",
            $file
        ))
    };
}

pub(super) fn current(sample_id: &str) -> Result<v3::Checked, Error> {
    let (world_body, place_bodies, souls) = match sample_id {
        "rain-window" => (
            body!("rain-window", "WORLD.txt"),
            [
                body!("rain-window", "places/lounge/PLACE.txt"),
                body!("rain-window", "places/kitchen/PLACE.txt"),
            ],
            [
                body!("rain-window", "residents/suzu/SOUL.txt"),
                body!("rain-window", "residents/nagi/SOUL.txt"),
                body!("rain-window", "residents/tsumugi/SOUL.txt"),
            ],
        ),
        "lantern-slope" => (
            body!("lantern-slope", "WORLD.txt"),
            [
                body!("lantern-slope", "places/hut/PLACE.txt"),
                body!("lantern-slope", "places/stairs/PLACE.txt"),
            ],
            [
                body!("lantern-slope", "residents/kohaku/SOUL.txt"),
                body!("lantern-slope", "residents/ari/SOUL.txt"),
                body!("lantern-slope", "residents/towa/SOUL.txt"),
            ],
        ),
        _ => return Err(Error::InvalidInput),
    };
    let catalog: Vec<Sample> =
        serde_json::from_str(include_str!("../../../../ui/src/worldSetSamples.json"))
            .map_err(|_| Error::InvariantViolation)?;
    let sample = catalog
        .into_iter()
        .find(|sample| sample.sample_id == sample_id)
        .ok_or(Error::InvariantViolation)?;
    if sample.places.len() != place_bodies.len() || sample.residents.len() != souls.len() {
        return Err(Error::InvariantViolation);
    }
    let world = v3::WorldEntry {
        key: sample.package_id.clone(),
        name: sample.name,
        interval_seconds: 30,
    };
    let places = sample
        .places
        .into_iter()
        .zip(place_bodies)
        .map(|(entry, body)| {
            (
                v3::PlaceEntry {
                    key: entry.key,
                    name: entry.name,
                    world: world.key.clone(),
                },
                body.into(),
            )
        })
        .collect();
    let residents = sample
        .residents
        .into_iter()
        .zip(souls)
        .map(|(entry, soul)| {
            (
                v3::ResidentEntry {
                    key: entry.key,
                    name: entry.name,
                    has_icon: false,
                    has_memory: false,
                    profile: v3::Profile {
                        values: InitialProfile {
                            stamina: Stamina::Unassessed,
                            memory: MemoryCapacity::Provisional,
                        },
                        stamina_origin: None,
                        trait_origin: None,
                    },
                },
                ResidentBody {
                    soul: soul.into(),
                    icon: None,
                },
                None,
            )
        })
        .collect();
    v3::decode(&v3::encode(&v3::Package {
        id: sample.package_id,
        worlds: vec![(world, world_body.into())],
        places,
        residents,
    })?)
}

// Models previously accepted bundled records for legacy store regression tests.
#[cfg(test)]
pub(super) fn package(sample_id: &str) -> Result<super::CheckedPackage, Error> {
    let sample = current(sample_id)?.package;
    let (world, body) = sample
        .worlds
        .into_iter()
        .next()
        .ok_or(Error::InvariantViolation)?;
    let (places, place_bodies): (Vec<_>, Vec<_>) = sample
        .places
        .into_iter()
        .map(|(entry, body)| {
            (
                super::Place {
                    place_key: entry.key,
                    name: entry.name,
                },
                body,
            )
        })
        .unzip();
    let (residents, souls) = sample
        .residents
        .into_iter()
        .enumerate()
        .map(|(index, (entry, body, _))| {
            (
                super::Resident {
                    resident_key: entry.key,
                    name: entry.name,
                    place_key: places[usize::from(index >= 2)].place_key.clone(),
                    has_icon: false,
                    initial_profile: entry.profile.values,
                },
                body,
            )
        })
        .unzip();
    let legacy = super::Package {
        id: sample.id,
        metadata: super::Metadata {
            name: world.name,
            interval_seconds: world.interval_seconds,
            initial_place_key: places[0].place_key.clone(),
            places,
            residents,
        },
        world: body,
        places: place_bodies,
        residents: souls,
    };
    super::decode(&super::encode(&legacy)?)
}
