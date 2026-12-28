//! Read-only input for a normal two-condition Fresh comparison.
use super::{
    ChangedDefinition, ComparisonSelection, Condition, Generation2Store, Preview, Resident,
    SelectedEvaluation, TextDefinition, Uuid,
};
use crate::local_evaluation::{
    definition_limits::DEFINITION_LIMIT,
    storage::{pin_input_directory, pin_input_root, TrialStorage},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
#[cfg(any(feature = "app-shell", test))]
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
    sync::Mutex,
};

const PLAN_FILE_LIMIT: usize = 64 * 1024;
const KIND: &str = "selectedFreshComparisonImport";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::local_evaluation) struct Header {
    pub(in crate::local_evaluation) kind: String,
    pub(in crate::local_evaluation) format_version: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlanFile {
    kind: String,
    format_version: u64,
    model: ExpectedModel,
    conditions: [ConditionReferences; 2],
    differences: Vec<ChangedDefinition>,
    residents: [ResidentReference; 3],
    repetitions: u8,
    max_turns: u16,
    turn_interval_seconds: u32,
    expected_limits: ExpectedLimits,
    planned_end_at: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConditionReferences {
    world: DefinitionReference,
    place: DefinitionReference,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResidentReference {
    resident_key: String,
    soul: DefinitionReference,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::local_evaluation) struct DefinitionReference {
    pub(in crate::local_evaluation) name: String,
    pub(in crate::local_evaluation) path: String,
    pub(in crate::local_evaluation) format_version: u64,
    pub(in crate::local_evaluation) sha256: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::local_evaluation) struct ExpectedModel {
    pub(in crate::local_evaluation) profile_id: String,
    pub(in crate::local_evaluation) connection_id: String,
    pub(in crate::local_evaluation) model_id: String,
    pub(in crate::local_evaluation) destination: String,
    pub(in crate::local_evaluation) adapter: String,
    pub(in crate::local_evaluation) context_limit: u32,
    pub(in crate::local_evaluation) max_output: u32,
    pub(in crate::local_evaluation) generation_timeout_seconds: u16,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::local_evaluation) struct ExpectedLimits {
    pub(in crate::local_evaluation) total_requests: u32,
    pub(in crate::local_evaluation) total_tokens: u64,
    pub(in crate::local_evaluation) deadline_seconds: u64,
    pub(in crate::local_evaluation) cost_ceiling: u64,
}

#[derive(Clone)]
struct Expectations {
    model: ExpectedModel,
    limits: ExpectedLimits,
    planned_end_at: String,
    planned_end_utc_ms: i64,
}

pub(in crate::local_evaluation) struct Loaded {
    pub(in crate::local_evaluation) selection: ComparisonSelection,
    expected: Expectations,
}

#[derive(Default)]
pub(in crate::local_evaluation) struct Session {
    current: Mutex<Option<Review>>,
}

#[derive(Clone)]
struct Review {
    id: Uuid,
    #[cfg(any(feature = "app-shell", test))]
    definition_id: Value,
    expected: Expectations,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportedPreview {
    import_id: Uuid,
    planned_end_at: String,
    planned_end_utc_ms: i64,
    mismatches: Vec<Mismatch>,
    preview: Preview,
}

#[derive(Serialize)]
struct Mismatch {
    field: &'static str,
    expected: Option<String>,
    actual: Option<String>,
}

impl Session {
    pub(in crate::local_evaluation) async fn import(
        &self,
        evaluation: &SelectedEvaluation,
        store: &Generation2Store,
        root: &Path,
        loaded: Loaded,
    ) -> Result<ImportedPreview, String> {
        let preview = preview(evaluation, store, root, loaded.selection).await?;
        let review = Review {
            id: Uuid::new_v4(),
            #[cfg(any(feature = "app-shell", test))]
            definition_id: preview.plan["definitionId"].clone(),
            expected: loaded.expected,
        };
        let response = review.response(preview);
        *self.current.lock().unwrap() = Some(review);
        Ok(response)
    }

    #[cfg(any(feature = "app-shell", test))]
    pub(in crate::local_evaluation) async fn recheck(
        &self,
        evaluation: &SelectedEvaluation,
        store: &Generation2Store,
        root: &Path,
        id: Uuid,
        selection: ComparisonSelection,
    ) -> Result<ImportedPreview, String> {
        let review = self
            .current
            .lock()
            .unwrap()
            .as_ref()
            .filter(|review| review.id == id)
            .cloned()
            .ok_or_else(|| problem("plan", "Expired"))?;
        let preview = preview(evaluation, store, root, selection).await?;
        if preview.plan["definitionId"] != review.definition_id {
            return Err(problem("plan", "DraftChanged"));
        }
        Ok(review.response(preview))
    }
}

async fn preview(
    evaluation: &SelectedEvaluation,
    store: &Generation2Store,
    root: &Path,
    selection: ComparisonSelection,
) -> Result<Preview, String> {
    use mederium_domain::Error;
    evaluation
        .preview_comparison(store, root, selection)
        .await
        .map_err(|error| match error {
            Error::ModelContractMissing => problem("model", "ModelUnavailable"),
            Error::InvalidInput => problem("plan", "InvalidSelection"),
            _ => crate::local_evaluation::definition_limits::size_problem(error)
                .unwrap_or_else(|| problem("plan", "PreviewUnavailable")),
        })
}

impl Review {
    fn response(&self, mut preview: Preview) -> ImportedPreview {
        let model = &self.expected.model;
        let limits = &self.expected.limits;
        let actual = &preview.plan["model"];
        let total = &preview.plan["total"];
        let mismatches: Vec<_> = [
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
                &total["requests"],
                json!(limits.total_requests),
            ),
            (
                "expectedLimits.totalTokens",
                &total["tokens"],
                json!(limits.total_tokens),
            ),
            (
                "expectedLimits.deadlineSeconds",
                &total["deadlineSeconds"],
                json!(limits.deadline_seconds),
            ),
            (
                "expectedLimits.costCeiling",
                &preview.plan["costCeiling"],
                json!(limits.cost_ceiling),
            ),
        ]
        .into_iter()
        .filter(|(_, actual, expected)| **actual != *expected)
        .map(|(field, actual, expected)| Mismatch {
            field,
            expected: expected.as_u64().map(|number| number.to_string()),
            actual: actual.as_u64().map(|number| number.to_string()),
        })
        .collect();
        if !mismatches.is_empty() {
            preview.confirmation.clear();
        }
        ImportedPreview {
            import_id: self.id,
            planned_end_at: self.expected.planned_end_at.clone(),
            planned_end_utc_ms: self.expected.planned_end_utc_ms,
            mismatches,
            preview,
        }
    }
}

fn problem(item: &'static str, reason: &'static str) -> String {
    format!("ComparisonImport:{item}:{reason}")
}

fn open_problem(item: &'static str, error: io::Error) -> String {
    problem(
        item,
        if error.kind() == io::ErrorKind::NotFound {
            "Missing"
        } else {
            "UnsafeOrUnreadable"
        },
    )
}

/// Win32 aliases, alternate data streams and separators cannot form a component.
pub(in crate::local_evaluation) fn safe_component(component: &str) -> bool {
    if component.is_empty()
        || component.ends_with(['.', ' '])
        || component
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return false;
    }
    let device = component
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let device = device.to_ascii_uppercase();
    !matches!(
        device.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !device
        .strip_prefix("COM")
        .or_else(|| device.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

pub(in crate::local_evaluation) fn read_bytes(
    path: &Path,
    item: &'static str,
    limit: usize,
) -> Result<Vec<u8>, String> {
    // read_published opens the leaf without traversing reparse points, checks
    // the same handle and denies writers and replacement while it is open.
    let bytes = TrialStorage::read_published(path, u64::MAX, |file| {
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    })
    .map_err(|error| open_problem(item, error))?;
    if bytes.len() > limit {
        return Err(problem(item, "TooLarge"));
    }
    Ok(bytes)
}

pub(in crate::local_evaluation) fn read_definition(
    root: &Path,
    reference: DefinitionReference,
    item: &'static str,
) -> Result<TextDefinition, String> {
    if reference.format_version != 1 {
        return Err(problem(item, "UnknownVersion"));
    }
    if reference.sha256.len() != 64
        || !reference
            .sha256
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(problem(item, "InvalidDigest"));
    }
    let mut components = reference.path.split('/').peekable();
    let mut path = root.to_path_buf();
    let mut directories: Vec<File> = Vec::new();
    if !components.clone().all(safe_component) {
        return Err(problem(item, "UnsafeReference"));
    }
    while let Some(component) = components.next() {
        path.push(component);
        if components.peek().is_some() {
            directories
                .push(pin_input_directory(&path).map_err(|error| open_problem(item, error))?);
        }
    }
    let bytes = read_bytes(&path, item, DEFINITION_LIMIT)?;
    if format!("{:x}", Sha256::digest(&bytes)) != reference.sha256 {
        return Err(problem(item, "DigestMismatch"));
    }
    let markdown = String::from_utf8(bytes).map_err(|_| problem(item, "InvalidUtf8"))?;
    let definition = TextDefinition {
        name: reference.name,
        markdown,
    };
    definition
        .validate()
        .map_err(|_| problem(item, "InvalidDefinition"))?;
    Ok(definition)
}

pub(in crate::local_evaluation) fn planned_end(value: &str) -> Result<i64, String> {
    let invalid = || problem("plannedEndAt", "InvalidTimestamp");
    let bytes = value.as_bytes();
    // Timestamp accepts ISO 8601 forms beyond RFC 3339. Keep the extended
    // date/time and require Z or a colon-separated numeric offset.
    let Some(
        [_, _, _, _, b'-', _, _, b'-', _, _, b'T' | b't', _, _, b':', _, _, b':', _, _, rest @ ..],
    ) = bytes.get(..)
    else {
        return Err(invalid());
    };
    let offset = if let Some(fraction) = rest.strip_prefix(b".") {
        let length = fraction.iter().take_while(|c| c.is_ascii_digit()).count();
        if length == 0 {
            return Err(invalid());
        }
        &fraction[length..]
    } else {
        rest
    };
    if !matches!(
        offset,
        [b'Z' | b'z']
            | [
                b'+' | b'-',
                b'0'..=b'9',
                b'0'..=b'9',
                b':',
                b'0'..=b'9',
                b'0'..=b'9'
            ]
    ) || !bytes[..19]
        .iter()
        .enumerate()
        .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13 | 16) || c.is_ascii_digit())
    {
        return Err(invalid());
    }
    value
        .parse::<jiff::Timestamp>()
        .map(|ts| ts.as_millisecond())
        .map_err(|_| invalid())
}

pub(in crate::local_evaluation) fn with_plan_text<T>(
    path: &Path,
    read: impl FnOnce(&Path, &str) -> Result<T, String>,
) -> Result<T, String> {
    let root = path
        .parent()
        .ok_or_else(|| problem("plan", "UnsafeReference"))?;
    if !path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(safe_component)
    {
        return Err(problem("plan", "UnsafeReference"));
    }
    let _directories = pin_input_root(root).map_err(|error| open_problem("plan", error))?;
    let raw = read_bytes(path, "plan", PLAN_FILE_LIMIT)?;
    let text = std::str::from_utf8(&raw).map_err(|_| problem("plan", "InvalidUtf8"))?;
    read(root, text)
}

#[cfg(any(feature = "app-shell", test))]
pub(in crate::local_evaluation) fn read(path: &Path) -> Result<Loaded, String> {
    with_plan_text(path, decode_comparison)
}

pub(in crate::local_evaluation) fn decode_comparison(
    root: &Path,
    text: &str,
) -> Result<Loaded, String> {
    let format = |_| problem("plan", "InvalidFormat");
    let header: Header = serde_json::from_str(text).map_err(format)?;
    if header.kind != KIND || header.format_version != 1 {
        return Err(problem("plan", "UnknownVersion"));
    }
    let PlanFile {
        kind,
        format_version,
        mut model,
        conditions: [a, b],
        differences,
        residents: [first, second, third],
        repetitions,
        max_turns,
        turn_interval_seconds,
        expected_limits,
        planned_end_at,
    } = serde_json::from_str(text).map_err(format)?;
    debug_assert!(kind == KIND && format_version == 1);
    model.destination = crate::catalog::connection_base_url(&model.destination)
        .map_err(|_| problem("model.destination", "InvalidDestination"))?;
    if expected_limits.cost_ceiling != 0 {
        return Err(problem("expectedLimits.costCeiling", "InvalidCost"));
    }
    let planned_end_utc_ms = planned_end(&planned_end_at)?;
    let resident = |entry: ResidentReference, item| {
        Ok::<_, String>(Resident {
            resident_key: entry.resident_key,
            soul: read_definition(root, entry.soul, item)?,
        })
    };
    Ok(Loaded {
        selection: ComparisonSelection {
            format_version: 1,
            conditions: [
                Condition {
                    world: read_definition(root, a.world, "A.world")?,
                    place: read_definition(root, a.place, "A.place")?,
                },
                Condition {
                    world: read_definition(root, b.world, "B.world")?,
                    place: read_definition(root, b.place, "B.place")?,
                },
            ],
            differences,
            residents: [
                resident(first, "residents[0].soul")?,
                resident(second, "residents[1].soul")?,
                resident(third, "residents[2].soul")?,
            ],
            profile_id: model.profile_id.clone(),
            repetitions,
            max_turns,
            turn_interval_seconds,
        },
        expected: Expectations {
            model,
            limits: expected_limits,
            planned_end_at,
            planned_end_utc_ms,
        },
    })
}

#[cfg(test)]
#[path = "comparison_import_tests.rs"]
pub(crate) mod tests;
