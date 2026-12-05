//! End-of-normal-turn energy plans for one scene. No clock, world budget or I/O.
use super::{
    activity::ActivityKind,
    energy::{Energy, EnergyBalance, DEFAULT_BALANCE},
};
use crate::Error;
use std::collections::BTreeSet;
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
    plan_recovery_with_balance(residents, speaker, vigor, outcome, &DEFAULT_BALANCE)
}
pub fn plan_recovery_with_balance<'a>(
    residents: &[ResidentEnergy<'a>],
    speaker: Option<&str>,
    vigor: Vigor,
    outcome: RecoveryOutcome,
    balance: &EnergyBalance,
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
                    ActivityKind::Normal => balance.normal_recovery_bp[index],
                    ActivityKind::Rest => balance.rest_recovery_bp[index],
                    ActivityKind::Maintenance => balance.maintenance_recovery_bp[index],
                }
            };
            let other = if normal
                && residents
                    .iter()
                    .any(|p| p.id != r.id && p.present && p.kind == ActivityKind::Maintenance)
            {
                balance.other_maintenance_bp[index]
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
