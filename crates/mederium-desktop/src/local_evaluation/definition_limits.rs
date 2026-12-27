//! Byte bounds for the normal-edition v4 evaluation format.
use mederium_domain::Error;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, io};

pub(crate) const DEFINITION_LIMIT: usize = 1024 * 1024;
pub(crate) const PLAN_LIMIT: usize = 8 * 1024 * 1024;
pub(super) const PLAN_DOCUMENT_LIMIT: u64 = PLAN_LIMIT as u64 + 8 * 1024;
pub(super) const START_LIMIT: u64 = 128 * 1024;
pub(super) const RESULT_LIMIT: u64 = 2 * 1024 * 1024;
pub(super) const SINGLE_RESULT_LIMIT: u64 = PLAN_DOCUMENT_LIMIT + RESULT_LIMIT;

pub(super) fn check_body(markdown: &str) -> Result<(), Error> {
    if markdown.len() > DEFINITION_LIMIT {
        return Err(Error::EvaluationDefinitionTooLarge(markdown.len()));
    }
    Ok(())
}

pub(super) fn check_plan(plan: &Value) -> Result<(), Error> {
    let bytes = json_size(plan).map_err(|_| Error::Storage)?;
    if bytes > PLAN_LIMIT {
        return Err(Error::EvaluationPlanTooLarge(bytes));
    }
    Ok(())
}

pub(crate) fn size_problem(error: Error) -> Option<String> {
    match error {
        Error::EvaluationDefinitionTooLarge(bytes) => Some(format!(
            "EvaluationDefinitionTooLarge:{bytes}:{DEFINITION_LIMIT}"
        )),
        Error::EvaluationPlanTooLarge(bytes) => {
            Some(format!("EvaluationPlanTooLarge:{bytes}:{PLAN_LIMIT}"))
        }
        _ => None,
    }
}

pub(super) fn start_problem(error: Error) -> String {
    size_problem(error).unwrap_or_else(|| "EvaluationSettingsUnavailable".into())
}

pub(super) fn json_size(value: &impl Serialize) -> serde_json::Result<usize> {
    #[derive(Default)]
    struct Count(usize);
    impl io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.checked_add(bytes.len()).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "evaluation JSON byte count overflow",
                )
            })?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count::default();
    serde_json::to_writer(&mut count, value)?;
    Ok(count.0)
}

#[derive(Clone, Copy)]
pub(super) enum PlanDocument {
    SingleStarted,
    SingleResult,
    Comparison,
}

impl PlanDocument {
    pub(super) fn limit(self) -> u64 {
        match self {
            Self::SingleStarted | Self::Comparison => PLAN_DOCUMENT_LIMIT,
            Self::SingleResult => SINGLE_RESULT_LIMIT,
        }
    }

    pub(super) fn legacy_limit(self) -> u64 {
        match self {
            Self::SingleStarted | Self::Comparison => START_LIMIT,
            Self::SingleResult => RESULT_LIMIT,
        }
    }

    pub(super) fn applies(self, document: &Value) -> bool {
        let kind = match self {
            Self::SingleStarted | Self::SingleResult => "selectedFreshEvaluation",
            Self::Comparison => "selectedFreshComparison",
        };
        document["formatVersion"] == 4 && document["kind"] == kind
    }

    pub(super) fn check(self, document: &Value) -> Result<(), Error> {
        fn body(definition: &Value) -> Result<(), Error> {
            check_body(definition["markdown"].as_str().ok_or(Error::InvalidInput)?)
        }
        let plan = &document["plan"];
        match self {
            Self::SingleStarted | Self::SingleResult => {
                for key in ["world", "place", "resident"] {
                    body(&plan["definitions"][key])?;
                }
            }
            Self::Comparison => {
                let selection = &plan["definition"];
                for condition in selection["conditions"]
                    .as_array()
                    .ok_or(Error::InvalidInput)?
                {
                    body(&condition["world"])?;
                    body(&condition["place"])?;
                }
                for resident in selection["residents"]
                    .as_array()
                    .ok_or(Error::InvalidInput)?
                {
                    body(&resident["soul"])?;
                }
            }
        }
        check_plan(plan)?;
        if matches!(self, Self::SingleResult) {
            let envelope: BTreeMap<_, _> = document
                .as_object()
                .ok_or(Error::InvalidInput)?
                .iter()
                .filter(|(key, _)| *key != "plan")
                .collect();
            if json_size(&envelope).map_err(|_| Error::Storage)? as u64 >= RESULT_LIMIT {
                return Err(Error::Storage);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_evaluation::storage::TrialStorage;
    use serde_json::json;
    use std::fs;

    #[test]
    fn pinned_plan_documents_enforce_physical_size_and_legacy_limits() {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../scripts/tests/evaluation_size_cases.json"
        ))
        .unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path();
        let comparison = json!({
            "kind": "selectedFreshComparison", "formatVersion": 4,
            "plan": { "definition": { "conditions": [], "residents": [] } },
        });
        let single = json!({
            "kind": "selectedFreshEvaluation", "formatVersion": 4,
            "plan": { "definitions": {
                "world": {"markdown": "世界"},
                "place": {"markdown": "場"},
                "resident": {"markdown": "住人"},
            } },
            "result": {},
        });
        for (key, doc, original) in [
            ("parent", PlanDocument::Comparison, comparison),
            ("singleResult", PlanDocument::SingleResult, single),
        ] {
            for bytes in cases[key].as_array().unwrap() {
                let bytes = bytes.as_u64().unwrap();
                let mut raw = serde_json::to_vec(&original).unwrap();
                raw.resize(bytes as usize - 1, b' ');
                raw.push(b'\n');
                fs::write(path.join("document.json"), raw).unwrap();
                let read = TrialStorage::read_plan_document(path, "document", doc);
                if bytes <= doc.limit() {
                    assert_eq!(read.unwrap(), original);
                } else {
                    assert!(read.is_err());
                }
            }
            let mut legacy = original;
            legacy["formatVersion"] = json!(1);
            let mut raw = serde_json::to_vec(&legacy).unwrap();
            raw.resize(doc.legacy_limit() as usize, b' ');
            fs::write(path.join("document.json"), &raw).unwrap();
            assert_eq!(
                TrialStorage::read_plan_document(path, "document", doc).unwrap(),
                legacy
            );
            raw.push(b'\n');
            fs::write(path.join("document.json"), &raw).unwrap();
            assert!(TrialStorage::read_plan_document(path, "document", doc).is_err());
        }
        for invalid in [b"{\"x\":\"\\ud800\"}".as_slice(), b"{\"x\":\"\xff\"}"] {
            fs::write(path.join("document.json"), invalid).unwrap();
            assert!(
                TrialStorage::read_plan_document(path, "document", PlanDocument::Comparison)
                    .is_err()
            );
        }
    }
}
