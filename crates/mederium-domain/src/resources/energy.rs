//! Resident energy is a fixed-capacity resource, never a daily world budget.
use super::usage::NormalizedUsage;
use crate::Error;
/// Game balance uses the persisted energy unit of existing assessments. A standard line costs about
/// one tenth of level 3 capacity without changing existing assessments.
#[derive(Clone, Copy)]
pub struct EnergyBalance {
    pub capacities: [i64; 5],
    pub units_per_speech_token: u32,
    /// Thresholds in descending order for Full, Ordinary and SomewhatTired.
    pub fatigue_thresholds_bp: [u16; 3],
    pub care_bp: u16,
    /// Recovery by vigor, ordered Calm, Moderate, Lively.
    pub normal_recovery_bp: [u16; 3],
    pub rest_recovery_bp: [u16; 3],
    pub maintenance_recovery_bp: [u16; 3],
    pub other_maintenance_bp: [u16; 3],
}
pub const DEFAULT_BALANCE: EnergyBalance = EnergyBalance {
    capacities: [60000, 80000, 100000, 120000, 140000],
    units_per_speech_token: 218,
    fatigue_thresholds_bp: [7500, 5000, 2500],
    care_bp: 2500,
    normal_recovery_bp: [250, 500, 1000],
    rest_recovery_bp: [750, 1500, 3000],
    maintenance_recovery_bp: [500, 1000, 2000],
    other_maintenance_bp: [250, 500, 1000],
};
pub const CAPACITIES: [i64; 5] = DEFAULT_BALANCE.capacities;

/// One estimated token per four UTF-8 bytes, rounded up.
pub fn estimated_speech_tokens(text: &str) -> i64 {
    text.len().div_ceil(4) as i64
}

impl EnergyBalance {
    pub fn care(&self, energy: Energy) -> Result<Recovery, Error> {
        energy.recover(self.care_bp)
    }
    /// Provider-independent local estimate used only for the game resource.
    /// The caller passes the final public text after validation.
    pub fn spend_for_speech(&self, energy: Energy, text: &str) -> Energy {
        let tokens = i128::from(estimated_speech_tokens(text));
        let cost = tokens * i128::from(self.units_per_speech_token);
        let spent = cost.min(i128::from(energy.raw.max(0))) as i64;
        Energy {
            raw: energy.raw - spent,
            ..energy
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaminaLevel(u8);
/// Validated private assessment. No Debug/serialization or observer projection.
#[derive(Clone, PartialEq, Eq)]
pub struct StaminaAssessment {
    level: StaminaLevel,
    reason: String,
}
impl StaminaAssessment {
    pub fn new(level: StaminaLevel, reason: String, empty_soul: bool) -> Result<Self, Error> {
        if reason.trim().is_empty()
            || reason.chars().count() > 500
            || reason.len() > 2048
            || (empty_soul && level.value() != 3)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self { level, reason })
    }
    pub fn level(&self) -> StaminaLevel {
        self.level
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
}
impl StaminaLevel {
    pub fn new(value: u8) -> Result<Self, Error> {
        if (1..=5).contains(&value) {
            Ok(Self(value))
        } else {
            Err(Error::InvalidInput)
        }
    }
    pub fn value(self) -> u8 {
        self.0
    }
    pub fn capacity(self) -> i64 {
        CAPACITIES[usize::from(self.0 - 1)]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fatigue {
    Full,
    Ordinary,
    SomewhatTired,
    VeryTired,
}
impl Fatigue {
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "元気いっぱい",
            Self::Ordinary => "普段どおり",
            Self::SomewhatTired => "少し疲れている",
            Self::VeryTired => "かなり疲れている",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergyAdmission {
    Ready,
    Insufficient,
    ExceedsCapacity,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Energy {
    level: StaminaLevel,
    capacity: i64,
    raw: i64,
    held: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergySettlement {
    Unknown,
    Known {
        energy: Energy,
        delta: i64,
        overrun: bool,
        discarded_credit: i64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostpaidEnergySettlement {
    pub energy: Energy,
    pub delta: i64,
    pub discarded_credit: i64,
    /// Charged usage that exceeded the energy available at settlement. Later
    /// corrections offset this amount before refunding energy to the resident.
    pub unapplied_debit: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub energy: Energy,
    pub requested: i64,
    pub applied: i64,
}
impl Energy {
    pub fn full(level: StaminaLevel) -> Self {
        let capacity = level.capacity();
        Self {
            level,
            capacity,
            raw: capacity,
            held: 0,
        }
    }
    pub fn full_with_balance(level: StaminaLevel, balance: &EnergyBalance) -> Result<Self, Error> {
        let capacity = balance.capacities[usize::from(level.value() - 1)];
        Self::restore_assessed(level, capacity, capacity, 0)
    }
    pub fn restore(level: StaminaLevel, raw: i64, held: i64) -> Result<Self, Error> {
        Self::restore_assessed(level, level.capacity(), raw, held)
    }
    /// Persistence supplies the capacity fixed by the successful assessment.
    /// It is not recomputed from today's defaults or a replacement model.
    pub fn restore_assessed(
        level: StaminaLevel,
        capacity: i64,
        raw: i64,
        held: i64,
    ) -> Result<Self, Error> {
        if capacity <= 0 || raw > capacity || held < 0 || held > capacity {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            level,
            capacity,
            raw,
            held,
        })
    }
    pub fn level(self) -> StaminaLevel {
        self.level
    }
    pub fn capacity(self) -> i64 {
        self.capacity
    }
    pub fn raw(self) -> i64 {
        self.raw
    }
    pub fn held(self) -> i64 {
        self.held
    }
    pub fn available(self) -> i64 {
        // Even a negative raw balance near i64::MIN has a well-defined zero
        // available quantity; subtract in the wider domain before clamping.
        (i128::from(self.raw) - i128::from(self.held)).max(0) as i64
    }
    pub fn fatigue(self) -> Fatigue {
        self.fatigue_with_balance(&DEFAULT_BALANCE)
    }
    pub fn fatigue_with_balance(self, balance: &EnergyBalance) -> Fatigue {
        let [full, ordinary, tired] = balance.fatigue_thresholds_bp;
        let scaled = i128::from(self.available()) * 10000;
        let capacity = i128::from(self.capacity());
        if scaled >= capacity * i128::from(full) {
            Fatigue::Full
        } else if scaled >= capacity * i128::from(ordinary) {
            Fatigue::Ordinary
        } else if scaled >= capacity * i128::from(tired) {
            Fatigue::SomewhatTired
        } else {
            Fatigue::VeryTired
        }
    }
    pub fn admission(self, reservation: i64) -> Result<EnergyAdmission, Error> {
        if reservation <= 0 {
            return Err(Error::InvalidInput);
        }
        Ok(if reservation > self.capacity() {
            EnergyAdmission::ExceedsCapacity
        } else if reservation > self.available() {
            EnergyAdmission::Insufficient
        } else {
            EnergyAdmission::Ready
        })
    }
    pub fn reserve(self, reservation: i64) -> Result<Self, Error> {
        match self.admission(reservation)? {
            EnergyAdmission::ExceedsCapacity => Err(Error::InvalidInput),
            EnergyAdmission::Insufficient => Err(Error::BudgetInsufficient),
            EnergyAdmission::Ready => Self::restore_assessed(
                self.level,
                self.capacity,
                self.raw,
                self.held.checked_add(reservation).ok_or(Error::Overflow)?,
            ),
        }
    }
    pub fn settle(
        self,
        reservation: i64,
        own_hold: i64,
        accounted: i64,
        usage: NormalizedUsage,
    ) -> Result<EnergySettlement, Error> {
        if reservation <= 0
            || own_hold < 0
            || own_hold > reservation
            || own_hold > self.held
            || accounted < 0
        {
            return Err(Error::InvalidInput);
        }
        let Some(target) = usage.total()? else {
            return Ok(EnergySettlement::Unknown);
        };
        let delta = target.checked_sub(accounted).ok_or(Error::Overflow)?;
        let raw = i128::from(self.raw) - i128::from(delta);
        let capped = raw.min(i128::from(self.capacity()));
        let discarded_credit = i64::try_from(raw - capped).map_err(|_| Error::Overflow)?;
        let energy = Self::restore_assessed(
            self.level,
            self.capacity,
            i64::try_from(capped).map_err(|_| Error::Overflow)?,
            self.held - own_hold,
        )?;
        Ok(EnergySettlement::Known {
            energy,
            delta,
            overrun: target > reservation,
            discarded_credit,
        })
    }
    pub fn charge_postpaid_usage(
        self,
        accounted: i64,
        target: i64,
        unapplied_debit: i64,
    ) -> Result<PostpaidEnergySettlement, Error> {
        if accounted < 0 || target < 0 || !(0..=accounted).contains(&unapplied_debit) {
            return Err(Error::InvalidInput);
        }
        let delta = target - accounted;
        let refunded_unapplied = (-delta).max(0).min(unapplied_debit);
        let raw = i128::from(self.raw);
        let candidate = raw - i128::from(delta) - i128::from(refunded_unapplied);
        // Keep any historical negative balance intact while creating no new debt.
        let floor = raw.min(0);
        let capped = candidate.clamp(floor, i128::from(self.capacity));
        let clipped = (floor - candidate).max(0);
        let unapplied_debit =
            i64::try_from(i128::from(unapplied_debit - refunded_unapplied) + clipped)
                .map_err(|_| Error::Overflow)?;
        let energy = Self::restore_assessed(self.level, self.capacity, capped as i64, self.held)?;
        Ok(PostpaidEnergySettlement {
            energy,
            delta,
            discarded_credit: i64::try_from((candidate - capped).max(0))
                .map_err(|_| Error::Overflow)?,
            unapplied_debit,
        })
    }
    pub fn recover(self, basis_points: u16) -> Result<Recovery, Error> {
        if basis_points > 10000 {
            return Err(Error::InvalidInput);
        }
        let requested =
            i64::try_from(i128::from(self.capacity()) * i128::from(basis_points) / 10000)
                .map_err(|_| Error::Overflow)?;
        let raw = i64::try_from(
            (i128::from(self.raw) + i128::from(requested)).min(i128::from(self.capacity)),
        )
        .map_err(|_| Error::Overflow)?;
        let energy = Self::restore_assessed(self.level, self.capacity, raw, self.held)?;
        Ok(Recovery {
            energy,
            requested,
            applied: raw - self.raw,
        })
    }
}
