//! Pure rules. No runtime, serialization, OS, clock, or random generator dependency.
pub mod budget;
pub mod companion;
pub mod configuration;
pub mod memory;
pub mod resources;
pub mod turn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    EvaluationDefinitionTooLarge(usize),
    EvaluationPlanTooLarge(usize),
    Overflow,
    Conflict,
    BudgetInsufficient,
    StaleBudgetSnapshot,
    InvariantViolation,
    AccountingReviewRequired,
    ConnectionResponseCheckRequired,
    AlreadySent,
    Storage,
    CredentialUnavailable,
    ConnectionAddressUnresolved,
    ConnectionNetworkUnavailable,
    ConnectionRouteChanged,
    ConnectionRouteBlocked,
    ConnectionTimedOut,
    RouteReviewExpired,
    ModelListAuthenticationRejected,
    ModelListEndpointNotFound,
    ModelListHttpRejected,
    ModelListResponseInvalid,
    ModelListCommunicationFailed,
    GateClosed,
    TurnCommunicationFailed,
    TurnResponseIncomplete,
    TurnResponseInvalid,
    TurnRetriesExhausted,
    TurnRetryEndUnconfirmed,
    TurnInterrupted,
    ModelVerificationRequired,
    ModelCapabilitiesChanged,
    ModelContractMissing,
    ModelSourceRequired,
    ModelInUse,
    CompanionModelInUse,
    ModelApiFormatInvalid,
    ModelReasoningUnavailable,
    SendingDisabled,
    RouteApprovalRequired,
    ApprovalRequired,
    WorldBudgetUnconfigured,
    WorldDeletionPending,
    WorldDeletionMetadataUnknown,
    ModelFixedSnapshotRequired,
    ModelContractChanged,
    ProbeContextLimitRequired,
    RequestBodyTooLarge,
    ModelContextExceeded,
    ProviderContextExceeded,
    MemoryCapacityExceeded,
    MemoryConfigurationBlocked,
    MemoryBackgroundExceedsContext,
    MemoryContextStillTooLarge,
    MemoryOrganizationFailed,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Settlement {
    pub consumed: i64,
    pub held: i64,
    pub delta: i64,
}

pub fn settlement(
    consumed: i64,
    held: i64,
    reservation_hold: i64,
    accounted: i64,
    target: i64,
) -> Result<Settlement, Error> {
    if [consumed, held, reservation_hold, accounted, target]
        .iter()
        .any(|v| *v < 0)
        || held < reservation_hold
        || consumed < accounted
    {
        return Err(Error::InvalidInput);
    }
    let delta = target.checked_sub(accounted).ok_or(Error::Overflow)?;
    Ok(Settlement {
        consumed: consumed.checked_add(delta).ok_or(Error::Overflow)?,
        held: held - reservation_hold,
        delta,
    })
}
