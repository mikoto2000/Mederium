//! Captures Native-owned transfer data without obtaining a network or execution permit.
use super::*;
use crate::resident_transfer::{AssessmentKind, WorldSetAssessment, WorldSetAssessmentReceipt};
use crate::{
    memory_trait_contract::{Assessment, Axis, Basis},
    resident_transfer::{
        AssessedState, AssessmentOrigin, AssessmentProvenance, CapturedRemembered,
        RememberedResident, ResidentDefinition, ResidentOrigin, SourceGuard, TransferMemoryTraits,
    },
};
use mederium_domain::{
    memory::{MemoryLevel, MemoryUnits},
    resources::energy::StaminaLevel,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, Transaction};
use uuid::Uuid;

impl Generation2Store {
    pub(crate) async fn capture_remembered(
        &self,
        guard: &SourceGuard,
    ) -> Result<CapturedRemembered, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        super::resident_transfer::check_destination(&mut tx, &guard.scope).await?;
        let captured = capture_remembered_in(&mut tx, guard).await?;
        tx.commit().await.map_err(storage)?;
        Ok(captured)
    }

    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) async fn capture_remembered_with_initial(
        &self,
        guard: &SourceGuard,
        authorize: impl Fn() -> Result<(), Error>,
    ) -> Result<crate::resident_transfer::initial_memory::Captured, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        super::resident_transfer::check_destination(&mut tx, &guard.scope).await?;
        authorize()?;
        let captured = capture_for_portability_in(&mut tx, guard).await?;
        authorize()?;
        tx.commit().await.map_err(storage)?;
        Ok(captured)
    }
}

pub(super) async fn capture_remembered_in(
    tx: &mut Transaction<'_, Sqlite>,
    guard: &SourceGuard,
) -> Result<CapturedRemembered, Error> {
    Ok(capture_in(tx, guard, false).await?.base)
}

pub(super) async fn capture_for_portability_in(
    tx: &mut Transaction<'_, Sqlite>,
    guard: &SourceGuard,
) -> Result<crate::resident_transfer::initial_memory::Captured, Error> {
    let captured = capture_in(tx, guard, true).await?;
    Ok(crate::resident_transfer::initial_memory::Captured {
        base: captured.base,
        initial: captured.initial,
    })
}

struct Capture {
    base: CapturedRemembered,
    initial: Option<crate::resident_transfer::initial_memory::Placement>,
}

async fn capture_in(
    tx: &mut Transaction<'_, Sqlite>,
    guard: &SourceGuard,
    allow_initial: bool,
) -> Result<Capture, Error> {
    let agent = &guard.resident_id;
    let source = sqlx::query(
            "SELECT a.data,st.execution_id,st.stamina_level,e.capacity,e.raw,e.held,
                    r.soul_sha256,r.revision AS resource_revision,e.revision AS energy_revision,
                    m.revision AS membership_revision,t.revision AS trait_revision,
                    t.origin,t.short_capacity,t.long_capacity,t.short_level,t.long_level,
                    t.short_basis,t.long_basis,t.soul_hash,t.evaluation_version,t.table_version,
                    t.execution_id AS trait_execution_id,s.id AS store_id,
                    se.world_id AS stamina_world,te.world_id AS trait_world,
                    p.stamina_origin,p.trait_origin
             FROM agents a JOIN resource_residents r ON r.agent_id=a.id AND r.world_id=a.world_id
             JOIN resident_assessments st ON st.agent_id=a.id JOIN resident_energy e ON e.agent_id=a.id
             JOIN memberships m ON m.agent_id=a.id JOIN resident_placements l ON l.agent_id=a.id
             JOIN resident_memory_traits t ON t.agent_id=a.id
             CROSS JOIN resource_store_identity s
             LEFT JOIN resource_executions se ON se.id=st.execution_id
             LEFT JOIN resource_executions te ON te.id=t.execution_id
             LEFT JOIN resident_remembered_transfers p ON p.agent_id=a.id
             WHERE a.id=? AND a.revision=? AND a.world_id=? AND r.state='Assessed' AND s.singleton=1
               AND l.place_id=? AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)",
        )
        .bind(agent)
        .bind(guard.resident_revision)
        .bind(&guard.scope.world_id)
        .bind(&guard.scope.place_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::Conflict)?;
    check_source_quiescent(tx, guard).await?;
    let origin = ResidentOrigin {
        store_id: uuid(source.get("store_id"))?,
        world_id: uuid(&guard.scope.world_id)?,
        place_id: Some(uuid(&guard.scope.place_id)?),
        resident_id: uuid(agent)?,
    };
    let agent: AgentDto = serde_json::from_str(source.get("data")).map_err(|_| Error::Storage)?;
    let soul_sha256 = Sha256::digest(agent.markdown.as_bytes()).into();
    if source.get::<&str, _>("soul_sha256")
        != format!("{:x}", Sha256::digest(agent.markdown.as_bytes()))
    {
        return Err(Error::Conflict);
    }
    let static_profile = if allow_initial {
        static_profile_in(tx, &origin, source.get("soul_sha256")).await?
    } else {
        None
    };
    let traits = match source.get::<&str, _>("origin") {
        "Provisional" => TransferMemoryTraits::Provisional,
        "Assessed" => {
            if source.get::<&str, _>("soul_hash") != source.get::<&str, _>("soul_sha256") {
                return Err(Error::Conflict);
            }
            TransferMemoryTraits::Assessed {
                axes: Assessment {
                    short: axis(source.get("short_level"), source.get("short_basis"))?,
                    long: axis(source.get("long_level"), source.get("long_basis"))?,
                },
                origin: provenance(
                    &origin,
                    source.get("trait_execution_id"),
                    source.get("trait_world"),
                    source.get("trait_origin"),
                    source.get("evaluation_version"),
                    soul_sha256,
                    static_profile
                        .as_ref()
                        .filter(|(_, _, traits)| *traits)
                        .map(|(receipt, _, _)| (receipt, AssessmentKind::MemoryTraits)),
                )?,
            }
        }
        _ => return Err(Error::Storage),
    };
    let stamina =
        u8::try_from(source.get::<i64, _>("stamina_level")).map_err(|_| Error::Storage)?;
    let assessment = AssessedState {
        stamina: StaminaLevel::new(stamina)?,
        stamina_origin: provenance(
            &origin,
            source.get("execution_id"),
            source.get("stamina_world"),
            source.get("stamina_origin"),
            crate::stamina_contract::VERSION,
            soul_sha256,
            static_profile
                .as_ref()
                .filter(|(_, stamina, _)| *stamina)
                .map(|(receipt, _, _)| (receipt, AssessmentKind::Stamina)),
        )?,
        energy_capacity: source.get("capacity"),
        raw_energy: source.get("raw"),
        memory_table_version: source.get("table_version"),
        short_capacity: units(source.get("short_capacity"))?,
        long_capacity: units(source.get("long_capacity"))?,
        traits,
    };
    let head =
        crate::memory::transfer_snapshot::capture_in(tx, &agent.id, &origin, allow_initial).await?;
    let state_stamp = Sha256::digest(
        serde_json::to_vec(&json!([
            &guard.scope.world_id,
            guard.scope.world_revision,
            &guard.scope.place_id,
            guard.scope.place_revision,
            &agent.id,
            agent.revision,
            source.get::<i64, _>("resource_revision"),
            source.get::<i64, _>("energy_revision"),
            source.get::<i64, _>("membership_revision"),
            source.get::<i64, _>("trait_revision"),
            head.revision,
            head.memory.high_water,
            head.memory.compacted_through
        ]))
        .map_err(|_| Error::Storage)?,
    )
    .into();
    let resident = RememberedResident {
        definition: ResidentDefinition {
            name: agent.name,
            soul: agent.markdown,
            icon_data_url: agent.icon_data_url,
        },
        assessment,
        memory: head.memory,
    };
    if head.initial.is_some() {
        resident.assessment.validate(&resident.definition.soul)?;
        resident
            .memory
            .validate_with_initial(resident.assessment.long_capacity)?;
    } else if allow_initial {
        resident.assessment.validate(&resident.definition.soul)?;
        resident
            .memory
            .validate(resident.assessment.long_capacity)?;
    } else {
        resident.validate_assessment_and_memory()?;
    }
    Ok(Capture {
        base: CapturedRemembered {
            origin,
            resident,
            state_stamp,
        },
        initial: head.initial,
    })
}

pub(super) async fn check_source_quiescent(
    tx: &mut Transaction<'_, Sqlite>,
    guard: &SourceGuard,
) -> Result<(), Error> {
    check_resident_quiescent(tx, &guard.scope.world_id, &guard.resident_id).await
}

pub(super) async fn check_resident_quiescent(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    agent: &str,
) -> Result<(), Error> {
    check_resident_scope_quiescent(tx, Some(world), agent).await
}

pub(super) async fn check_resident_scope_quiescent(
    tx: &mut Transaction<'_, Sqlite>,
    world: Option<&str>,
    agent: &str,
) -> Result<(), Error> {
    let blocked: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM memory_jobs WHERE agent_id=?1 AND status NOT IN ('Committed','Superseded'))
              OR EXISTS(SELECT 1 FROM resident_energy WHERE agent_id=?1 AND held<>0)
              OR EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=?1 AND state='Evaluating')
              OR EXISTS(SELECT 1 FROM memory_h1_reset_required WHERE world_id=?2)
              OR EXISTS(SELECT 1 FROM resource_memory_recovery_runs r
                  JOIN resource_memory_recovery_reviews v ON v.id=r.review_id
                  WHERE v.world_id=?2 AND r.state='Active')
              OR EXISTS(SELECT 1 FROM resource_clock WHERE singleton=1 AND review IS NOT NULL)
              OR EXISTS(SELECT 1 FROM care_queue q WHERE q.world_id=?2 AND NOT EXISTS(
                  SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id))
              OR EXISTS(SELECT 1 FROM resource_executions e
                  LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
                  LEFT JOIN resource_header_facts h ON h.execution_id=e.id
                  LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
                  WHERE e.agent_id=?1
                  AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
                  AND (u.total IS NULL OR (h.execution_id IS NULL AND c.status IS NOT 'Response')
                    OR EXISTS(SELECT 1 FROM resource_required_accounts a
                      WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions v
                          WHERE v.execution_id=e.id AND v.account=a.account AND v.usage_revision=u.revision))))",
        )
        .bind(agent)
        .bind(world)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if blocked {
        return Err(Error::GateClosed);
    }

    Ok(())
}

pub(super) fn provenance(
    resident: &ResidentOrigin,
    execution: Option<&str>,
    execution_world: Option<&str>,
    transferred: Option<&str>,
    version: &str,
    soul_sha256: [u8; 32],
    static_source: Option<(&WorldSetAssessmentReceipt, AssessmentKind)>,
) -> Result<AssessmentOrigin, Error> {
    if let Some(id) = execution {
        let mut origin = resident.clone();
        if let Some(world) = execution_world {
            origin.world_id = uuid(world)?;
            // These evaluations have a world scope, with no recorded place.
            origin.place_id = None;
        }
        return Ok(AssessmentProvenance {
            resident: origin,
            execution_id: uuid(id)?,
            version: version.into(),
            soul_sha256,
        }
        .into());
    }
    if let Some(transferred) = transferred {
        return serde_json::from_str(transferred).map_err(|_| Error::Storage);
    }
    if let Some((receipt, kind)) = static_source {
        return Ok(AssessmentOrigin::WorldSet(WorldSetAssessment {
            receipt: receipt.clone(),
            version: version.into(),
            soul_sha256,
            kind,
        }));
    }
    Err(Error::Conflict)
}

pub(super) async fn static_profile_in(
    tx: &mut Transaction<'_, Sqlite>,
    owner: &ResidentOrigin,
    soul_sha256: &str,
) -> Result<Option<(WorldSetAssessmentReceipt, bool, bool)>, Error> {
    let source: Option<(String, String, String, String, bool, bool)> = sqlx::query_as(
        "SELECT r.operation_id,r.package_id,r.fingerprint,p.world_id,p.stamina_assessed,p.traits_assessed
         FROM world_set_profile_origins p JOIN world_set_receipts r
           ON r.operation_id=p.operation_id AND r.world_id=p.world_id
         WHERE p.agent_id=? AND p.soul_sha256=?",
    )
    .bind(owner.resident_id.to_string())
    .bind(soul_sha256)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    source
        .map(
            |(acceptance, package, package_sha256, world, stamina, traits)| {
                Ok((
                    WorldSetAssessmentReceipt {
                        store_id: owner.store_id,
                        world_id: uuid(&world)?,
                        resident_id: owner.resident_id,
                        acceptance_id: uuid(&acceptance)?,
                        package_id: uuid(&package)?,
                        package_sha256,
                    },
                    stamina,
                    traits,
                ))
            },
        )
        .transpose()
}

fn axis(level: i64, basis: &str) -> Result<Axis, Error> {
    let level = u8::try_from(level).map_err(|_| Error::Storage)?;
    Ok(Axis {
        level: MemoryLevel::try_from(level)?,
        basis: match basis {
            "Supported" => Basis::Supported,
            "InsufficientEvidence" => Basis::InsufficientEvidence,
            "Indeterminate" => Basis::Indeterminate,
            _ => return Err(Error::Storage),
        },
    })
}

fn units(value: i64) -> Result<MemoryUnits, Error> {
    Ok(MemoryUnits::new(
        u64::try_from(value).map_err(|_| Error::Storage)?,
    ))
}

fn uuid(value: &str) -> Result<Uuid, Error> {
    Uuid::parse_str(value).map_err(|_| Error::Storage)
}
