//! Build definition-only packages from the bundled catalog and text.
use super::{
    decode, encode, CheckedPackage, InitialProfile, MemoryCapacity, Metadata, Package, Place,
    Resident, ResidentBody, Stamina,
};
use mederium_domain::Error;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    sample_id: String,
    package_id: String,
    name: String,
    initial_place_key: String,
    places: Vec<SamplePlace>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SamplePlace {
    place_key: String,
    name: String,
    residents: Vec<SampleResident>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SampleResident {
    resident_key: String,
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

struct PlaceText {
    place: &'static str,
    souls: &'static [&'static str],
}

pub(super) fn package(sample_id: &str) -> Result<CheckedPackage, Error> {
    // Only these built-in IDs select assets. Neither IPC nor catalog keys select filesystem paths.
    let (world, text): (&str, &[PlaceText]) = match sample_id {
        "rain-window" => (
            body!("rain-window", "WORLD.txt"),
            &[
                PlaceText {
                    place: body!("rain-window", "places/lounge/PLACE.txt"),
                    souls: &[
                        body!("rain-window", "residents/suzu/SOUL.txt"),
                        body!("rain-window", "residents/nagi/SOUL.txt"),
                    ],
                },
                PlaceText {
                    place: body!("rain-window", "places/kitchen/PLACE.txt"),
                    souls: &[body!("rain-window", "residents/tsumugi/SOUL.txt")],
                },
            ],
        ),
        "lantern-slope" => (
            body!("lantern-slope", "WORLD.txt"),
            &[
                PlaceText {
                    place: body!("lantern-slope", "places/hut/PLACE.txt"),
                    souls: &[
                        body!("lantern-slope", "residents/kohaku/SOUL.txt"),
                        body!("lantern-slope", "residents/ari/SOUL.txt"),
                    ],
                },
                PlaceText {
                    place: body!("lantern-slope", "places/stairs/PLACE.txt"),
                    souls: &[body!("lantern-slope", "residents/towa/SOUL.txt")],
                },
            ],
        ),
        _ => return Err(Error::InvalidInput),
    };
    let catalog: Vec<Sample> =
        serde_json::from_str(include_str!("../../../../ui/src/worldSetSamples.json"))
            .map_err(|_| Error::InvariantViolation)?;
    let sample = catalog
        .into_iter()
        .find(|entry| entry.sample_id == sample_id)
        .ok_or(Error::InvariantViolation)?;
    if sample.places.len() != text.len() {
        return Err(Error::InvariantViolation);
    }
    let mut package = Package {
        id: sample.package_id,
        metadata: Metadata {
            name: sample.name,
            interval_seconds: 30,
            initial_place_key: sample.initial_place_key,
            places: Vec::new(),
            residents: Vec::new(),
        },
        world: world.to_owned(),
        places: Vec::new(),
        residents: Vec::new(),
    };
    for (place, text) in sample.places.into_iter().zip(text) {
        if place.residents.len() != text.souls.len() {
            return Err(Error::InvariantViolation);
        }
        for (resident, soul) in place.residents.into_iter().zip(text.souls) {
            package.metadata.residents.push(Resident {
                resident_key: resident.resident_key,
                name: resident.name,
                place_key: place.place_key.clone(),
                has_icon: false,
                initial_profile: InitialProfile {
                    stamina: Stamina::Unassessed,
                    memory: MemoryCapacity::Provisional,
                },
            });
            package.residents.push(ResidentBody {
                soul: (*soul).to_owned(),
                icon: None,
            });
        }
        package.metadata.places.push(Place {
            place_key: place.place_key,
            name: place.name,
        });
        package.places.push(text.place.to_owned());
    }
    decode(&encode(&package)?)
}
