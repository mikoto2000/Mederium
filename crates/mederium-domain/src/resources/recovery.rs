//! End-of-normal-turn energy plans for one scene. No clock, world budget or I/O.
use super::{activity::ActivityKind, energy::Energy};
use crate::Error;
use std::collections::BTreeSet;
// Alpha constants: only the selected vigor is a user setting.
const NORMAL: [u16; 3] = [250, 500, 1000];
const REST: [u16; 3] = [750, 1500, 3000];
const MAINTENANCE: [u16; 3] = [500, 1000, 2000];
const OTHER_MAINTENANCE: [u16; 3] = [250, 500, 1000];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vigor {
    Calm,
    #[default]
    Moderate,
    Lively,
}
impl Vigor {
    fn index(self) -> usize {
        match self {
            Self::Calm => 0,
            Self::Moderate => 1,
            Self::Lively => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryOutcome {
    Normal,
    Failed,
    Interrupted,
}
#[derive(Clone, Copy)]
pub struct ResidentEnergy<'a> {
    pub id: &'a str,
    pub energy: Energy,
    pub present: bool,
    pub kind: ActivityKind,
}
pub struct RecoveryGrant<'a> {
    pub id: &'a str,
    pub energy: Energy,
    pub own_requested: i64,
    pub own_applied: i64,
    pub other_requested: i64,
    pub other_applied: i64,
}
/// Participants must belong to the same frozen scene. Pending residents have no
/// Energy and cannot enter this plan. Persistence applies it once per turn ID.
pub fn plan_recovery<'a>(
    residents: &[ResidentEnergy<'a>],
    speaker: Option<&str>,
    vigor: Vigor,
    outcome: RecoveryOutcome,
) -> Result<Vec<RecoveryGrant<'a>>, Error> {
    let mut ids = BTreeSet::new();
    if residents
        .iter()
        .any(|r| r.id.trim().is_empty() || r.id.trim() != r.id || !ids.insert(r.id))
        || speaker.is_some_and(|id| !residents.iter().any(|r| r.id == id && r.present))
    {
        return Err(Error::InvalidInput);
    }
    let index = vigor.index();
    residents
        .iter()
        .map(|r| {
            let normal = outcome == RecoveryOutcome::Normal && r.present;
            let own = if !normal || speaker == Some(r.id) {
                0
            } else {
                match r.kind {
                    ActivityKind::Normal => NORMAL[index],
                    ActivityKind::Rest => REST[index],
                    ActivityKind::Maintenance => MAINTENANCE[index],
                }
            };
            let other = if normal
                && residents
                    .iter()
                    .any(|p| p.id != r.id && p.present && p.kind == ActivityKind::Maintenance)
            {
                OTHER_MAINTENANCE[index]
            } else {
                0
            };
            let own = r.energy.recover(own)?;
            let other = own.energy.recover(other)?;
            Ok(RecoveryGrant {
                id: r.id,
                energy: other.energy,
                own_requested: own.requested,
                own_applied: own.applied,
                other_requested: other.requested,
                other_applied: other.applied,
            })
        })
        .collect()
}
