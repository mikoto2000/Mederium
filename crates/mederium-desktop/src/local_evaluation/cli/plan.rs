use super::super::{
    definition_limits::{check_plan, start_problem},
    selected::{
        multi::{
            import::{
                decode_comparison, planned_end, read_definition, with_plan_text,
                DefinitionReference, ExpectedLimits, ExpectedModel, Header, Loaded, Session,
            },
            ComparisonSelection, TextDefinition,
        },
        Selection,
    },
    LocalEvaluation,
};
use crate::{
    catalog::{normalize_agent, normalize_place, normalize_world, AgentDto, PlaceDto, WorldDto},
    generation2::Generation2Store,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

const SINGLE: &str = "selectedFreshSingleImport";
const COMPARISON: &str = "selectedFreshComparisonImport";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SingleFile {
    kind: String,
    format_version: u64,
    model: ExpectedModel,
    world: DefinitionReference,
    place: DefinitionReference,
    soul: DefinitionReference,
    max_turns: u16,
    turn_interval_seconds: u32,
    expected_limits: ExpectedLimits,
    planned_end_at: String,
}

pub(super) struct Single {
    file: SingleFile,
    world: TextDefinition,
    place: TextDefinition,
    soul: TextDefinition,
    planned_end_utc_ms: i64,
}

enum Input {
    Single(Box<Single>),
    Comparison(Loaded),
}

pub(super) enum Selected {
    Single(Selection),
    Comparison(ComparisonSelection),
}

pub(super) struct Prepared {
    pub selection: Selected,
    pub preview: Value,
    pub native_confirmation: String,
}

fn read(path: &Path) -> Result<Input, String> {
    with_plan_text(path, |root, text| {
        let header: Header = serde_json::from_str(text).map_err(|_| "EvaluationPlanInvalid")?;
        if header.format_version != 1 {
            return Err("EvaluationPlanVersion".into());
        }
        match header.kind.as_str() {
            COMPARISON => decode_comparison(root, text).map(Input::Comparison),
            SINGLE => Single::load(root, text).map(Box::new).map(Input::Single),
            _ => Err("EvaluationPlanKind".into()),
        }
    })
}

impl Single {
    fn load(root: &Path, text: &str) -> Result<Self, String> {
        let mut file: SingleFile =
            serde_json::from_str(text).map_err(|_| "EvaluationPlanInvalid")?;
        if file.kind != SINGLE
            || file.format_version != 1
            || file.expected_limits.cost_ceiling != 0
            || !(1..=100).contains(&file.max_turns)
        {
            return Err("EvaluationPlanInvalid".into());
        }
        file.model.destination = crate::catalog::connection_base_url(&file.model.destination)
            .map_err(|_| "EvaluationPlanInvalid")?;
        let planned_end_utc_ms = planned_end(&file.planned_end_at)?;
        let parsed = Self {
            world: read_definition(root, file.world.clone(), "world")?,
            place: read_definition(root, file.place.clone(), "place")?,
            soul: read_definition(root, file.soul.clone(), "soul")?,
            file,
            planned_end_utc_ms,
        };
        check_plan(&json!({"world":parsed.world, "place":parsed.place, "resident":parsed.soul}))
            .map_err(start_problem)?;
        Ok(parsed)
    }

    fn select(&self, catalog: &crate::catalog::Catalog) -> Result<Selection, String> {
        let (Some(world), Some(place), [agent]) =
            (&catalog.world, &catalog.place, catalog.agents.as_slice())
        else {
            return Err("EvaluationSinglePreparationRequired".into());
        };
        if world.name != self.world.name
            || world.markdown != self.world.markdown
            || world.interval_seconds != self.file.turn_interval_seconds
            || place.name != self.place.name
            || place.markdown != self.place.markdown
            || agent.name != self.soul.name
            || agent.markdown != self.soul.markdown
        {
            return Err("EvaluationSingleDefinitionChanged".into());
        }
        Ok(Selection {
            world_id: world.id.clone(),
            place_id: place.id.clone(),
            resident_id: agent.id.clone(),
            profile_id: self.file.model.profile_id.clone(),
            max_turns: self.file.max_turns,
        })
    }

    async fn prepare(self, store: &Generation2Store) -> Result<Selection, String> {
        let catalog = store.catalog().await.map_err(start_problem)?;
        if !catalog
            .profiles
            .iter()
            .any(|p| p.id == self.file.model.profile_id)
        {
            return Err("EvaluationModelUnavailable".into());
        }
        if catalog.world.is_some() {
            return self.select(&catalog);
        }
        let world = normalize_world(WorldDto {
            id: Uuid::new_v4().to_string(),
            name: self.world.name,
            markdown: self.world.markdown,
            revision: 0,
            interval_seconds: self.file.turn_interval_seconds,
        })
        .map_err(start_problem)?;
        let place = normalize_place(PlaceDto {
            id: Uuid::new_v4().to_string(),
            world_id: world.id.clone(),
            name: self.place.name,
            markdown: self.place.markdown,
            revision: 0,
        })
        .map_err(start_problem)?;
        let agent = normalize_agent(AgentDto {
            id: Uuid::new_v4().to_string(),
            world_id: world.id.clone(),
            name: self.soul.name,
            markdown: self.soul.markdown,
            revision: 0,
            model_profile_id: None,
            icon_data_url: None,
        })
        .map_err(start_problem)?;
        let selection = Selection {
            world_id: world.id.clone(),
            place_id: place.id.clone(),
            resident_id: agent.id.clone(),
            profile_id: self.file.model.profile_id,
            max_turns: self.file.max_turns,
        };
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| "EvaluationCatalogUnavailable")?;
        Generation2Store::register_definitions_in(&mut tx, world, place, vec![agent])
            .await
            .map_err(start_problem)?;
        tx.commit()
            .await
            .map_err(|_| "EvaluationCatalogUnavailable")?;
        Ok(selection)
    }

    fn mismatches(&self, native: &Value) -> Vec<Value> {
        let model = &self.file.model;
        let limits = &self.file.expected_limits;
        let plan = &native["plan"];
        let actual = &plan["model"];
        let comparisons = [
            (
                "model.connectionId",
                &actual["connectionId"],
                json!(model.connection_id),
            ),
            ("model.modelId", &actual["name"], json!(model.model_id)),
            (
                "model.destination",
                &actual["destination"],
                json!(model.destination),
            ),
            ("model.adapter", &actual["adapter"], json!(model.adapter)),
            (
                "model.contextLimit",
                &actual["contextLimit"],
                json!(model.context_limit),
            ),
            (
                "model.maxOutput",
                &actual["maxOutput"],
                json!(model.max_output),
            ),
            (
                "model.generationTimeoutSeconds",
                &actual["generationTimeoutSeconds"],
                json!(model.generation_timeout_seconds),
            ),
            (
                "expectedLimits.totalRequests",
                &plan["requestLimit"],
                json!(limits.total_requests),
            ),
            (
                "expectedLimits.totalTokens",
                &plan["tokenLimit"],
                json!(limits.total_tokens),
            ),
            (
                "expectedLimits.deadlineSeconds",
                &plan["deadlineSeconds"],
                json!(limits.deadline_seconds),
            ),
            (
                "expectedLimits.costCeiling",
                &plan["costCeiling"]["amountMicros"],
                json!(limits.cost_ceiling),
            ),
        ];
        comparisons
            .into_iter()
            .filter(|(_, actual, expected)| *actual != expected)
            .map(|(field, _, _)| json!({"field":field}))
            .collect()
    }
}

pub(super) async fn prepare_single(store: &Generation2Store, path: &Path) -> Result<Value, String> {
    let Input::Single(single) = read(path)? else {
        return Err("EvaluationSinglePlanRequired".into());
    };
    let selection = single.prepare(store).await?;
    Ok(json!({
        "kind": SINGLE, "worldId": selection.world_id, "placeId": selection.place_id,
        "residentId": selection.resident_id, "profileId": selection.profile_id,
    }))
}

pub(super) async fn review(
    evaluation: &LocalEvaluation,
    store: &Generation2Store,
    workspace_id: &str,
    path: &Path,
) -> Result<Prepared, String> {
    let (kind, selection, mut native, mismatches, end, end_ms) = match read(path)? {
        Input::Single(single) => {
            let selection = single.select(&store.catalog().await.map_err(start_problem)?)?;
            let native = evaluation
                .preview_selected(store, &selection)
                .await
                .map_err(start_problem)?;
            let native =
                serde_json::to_value(native).map_err(|_| "EvaluationPreviewUnavailable")?;
            let mismatches = json!(single.mismatches(&native));
            (
                SINGLE,
                Selected::Single(selection),
                native,
                mismatches,
                json!(single.file.planned_end_at),
                single.planned_end_utc_ms,
            )
        }
        Input::Comparison(loaded) => {
            let selection = loaded.selection.clone();
            let imported = Session::default()
                .import(&evaluation.selected, store, &evaluation.root, loaded)
                .await?;
            let imported =
                serde_json::to_value(imported).map_err(|_| "EvaluationPreviewUnavailable")?;
            let end_ms = imported["plannedEndUtcMs"]
                .as_i64()
                .ok_or("EvaluationPreviewUnavailable")?;
            (
                COMPARISON,
                Selected::Comparison(selection),
                imported["preview"].clone(),
                imported["mismatches"].clone(),
                imported["plannedEndAt"].clone(),
                end_ms,
            )
        }
    };
    let native_confirmation = native["confirmation"]
        .take()
        .as_str()
        .ok_or("EvaluationPreviewUnavailable")?
        .to_owned();
    let profile = native["plan"]["model"]["id"]
        .as_str()
        .ok_or("EvaluationPreviewUnavailable")?;
    let model = store
        .load_token_model(profile)
        .await
        .map_err(start_problem)?;
    use crate::resource_ledger::TokenPurpose;
    let reasoning = model.evaluation_reasoning();
    native["effectiveReasoning"] = json!({
        "decision": reasoning.mode_for(TokenPurpose::Decision),
        "utterance": reasoning.mode_for(TokenPurpose::Utterance),
        "summary": reasoning.mode_for(TokenPurpose::Summary),
    });
    let expired = jiff::Timestamp::now().as_millisecond() >= end_ms;
    let confirmation = if native_confirmation.is_empty()
        || !native["problem"].is_null()
        || mismatches.as_array().is_none_or(|rows| !rows.is_empty())
        || expired
    {
        None
    } else {
        let payload = serde_json::to_vec(&json!([workspace_id, kind, native_confirmation, end]))
            .map_err(|_| "EvaluationPreviewUnavailable")?;
        Some(format!("{:x}", Sha256::digest(payload)))
    };
    let preview = json!({
        "kind": kind, "plannedEndAt": end, "plannedEndUtcMs": end_ms, "plannedEndPassed": expired,
        "preview": native, "mismatches": mismatches, "confirmation": confirmation,
    });
    Ok(Prepared {
        selection,
        preview,
        native_confirmation,
    })
}
