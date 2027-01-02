//! Read-only normal-product usage projection. Never return native request identity.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageQuery {
    pub world_id: String,
    pub from_ms: String,
    pub to_ms: String,
    pub connection_id: Option<String>,
    pub model_id: Option<String>,
    pub page: u32,
    pub page_size: u16,
}
impl UsageQuery {
    pub(super) fn validate(&self) -> Result<(i64, i64), Error> {
        uuid(&self.world_id)?;
        self.validate_bounds()
    }
    pub(super) fn validate_bounds(&self) -> Result<(i64, i64), Error> {
        if let Some(id) = &self.connection_id {
            uuid(id)?;
        }
        if self
            .model_id
            .as_ref()
            .is_some_and(|s| s.is_empty() || s.len() > 2000 || s.chars().any(char::is_control))
            || self.page_size == 0
            || self.page_size > 100
        {
            return Err(Error::InvalidInput);
        }
        let parse = |s: &str| {
            s.parse::<i64>()
                .ok()
                .filter(|n| *n >= 0 && n.to_string() == s)
                .ok_or(Error::InvalidInput)
        };
        let (from, to) = (parse(&self.from_ms)?, parse(&self.to_ms)?);
        if from >= to {
            return Err(Error::InvalidInput);
        }
        Ok((from, to))
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRow {
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_timeout_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_elapsed_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_transport_failure: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision_failure: Option<crate::resource_decision_contract::DecisionFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision_turn_id: Option<String>,
    pub world_id: String,
    pub period_id: Option<String>,
    pub accepted_ms: String,
    pub category: String,
    pub purpose: Option<String>,
    pub scope: String,
    pub connection_id: String,
    pub connection_name: String,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub transmission: &'static str,
    pub usage_status: &'static str,
    pub input: Option<String>,
    pub output: Option<String>,
    pub total: Option<String>,
    pub count_towards_world_budget: Option<bool>,
    pub budget_charged: Option<String>,
    pub input_source: Option<String>,
    pub output_source: Option<String>,
    pub cached_input: Option<String>,
    pub reasoning_output: Option<String>,
    pub settlement: &'static str,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageGroup {
    pub category: String,
    pub purpose: Option<String>,
    pub scope: String,
    pub connection_id: String,
    pub connection_name: String,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub requests: String,
    pub metadata_requests: String,
    pub transmission_unknown: String,
    pub usage_unknown: String,
    pub measured: String,
    pub estimated: String,
    pub partial: String,
    /// Known subtotals; missing quantities are counted separately, never zero facts.
    pub input: String,
    pub output: String,
    pub total: String,
    pub cached_input: Option<String>,
    pub reasoning_output: Option<String>,
    pub budget_charged: String,
    pub budget_excluded: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    pub rows: Vec<UsageRow>,
    pub groups: Vec<UsageGroup>,
    pub row_count: String,
    pub known_total: String,
    pub budget_charged: String,
    pub budget_excluded: String,
}

// One read transaction, immutable acceptance timestamp, stable row ordering.
// Metadata input-count results are not generation usage and have no token columns.
const SQL: &str = r#"
WITH facts AS (
 SELECT e.id,e.world_id,e.period_id,e.created_ms,'Generation' category,e.scope,
 json_extract(e.identity,'$.connectionId') connection_id,json_extract(e.identity,'$.connectionName') connection_name,
 json_extract(e.identity,'$.modelId') model_id,json_extract(e.identity,'$.modelName') model_name,
 CASE WHEN n.execution_id IS NOT NULL THEN 'Unsent' WHEN d.execution_id IS NULL THEN 'Reserved' WHEN h.execution_id IS NOT NULL OR c.status='Response' THEN 'Sent' ELSE 'Unknown' END transmission,
 u.total,u.evidence, timing.timeout_ms,timing.elapsed_ms,CASE WHEN timing.execution_id IS NOT NULL THEN tf.reason END transport_failure,
 df.code decision_code,df.field decision_field,CASE WHEN df.execution_id IS NOT NULL THEN e.turn_id END decision_turn_id,
 CASE e.scope WHEN 'World' THEN COALESCE(json_extract(e.identity,'$.countTowardsWorldBudget'),1) END count_towards_world_budget,
 CASE WHEN EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=e.id AND v.account='World') THEN w.accounted END budget_charged,
 EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)) unsettled,e.purpose
 FROM resource_executions e
 LEFT JOIN resource_dispatch_claims d ON d.execution_id=e.id
 LEFT JOIN resource_unsent_receipts n ON n.execution_id=e.id
 LEFT JOIN resource_header_facts h ON h.execution_id=e.id
 LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
 LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
 LEFT JOIN resource_generation_timings timing ON timing.execution_id=e.id
 LEFT JOIN resource_transport_failures tf ON tf.execution_id=e.id
 LEFT JOIN resource_decision_failures df ON df.execution_id=e.id
 LEFT JOIN resource_world_account_state w ON w.execution_id=e.id
 UNION ALL
 SELECT m.id,x.world_id,x.period_id,m.created_utc_ms,'InputCount',x.scope,
 json_extract(m.identity,'$.connectionId'),json_extract(m.identity,'$.connectionName'),json_extract(m.identity,'$.modelId'),json_extract(m.identity,'$.modelName'),
 CASE WHEN c.status='NotDispatched' THEN 'Unsent' WHEN d.count_id IS NULL THEN 'Reserved' WHEN h.count_id IS NOT NULL THEN 'Sent' ELSE 'Unknown' END,
 NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,NULL
 FROM resource_metadata_counts m JOIN resource_metadata_context x ON x.count_id=m.id
 LEFT JOIN resource_metadata_claims d ON d.count_id=m.id
 LEFT JOIN resource_metadata_headers h ON h.count_id=m.id
 LEFT JOIN resource_metadata_completions c ON c.count_id=m.id
 UNION ALL
 SELECT m.id,m.world_id,m.period_id,m.created_ms,'ModelList','Metadata',m.connection_id,m.connection_name,NULL,NULL,
 CASE WHEN o.status='Unsent' THEN 'Unsent' WHEN o.http_status IS NOT NULL THEN 'Sent' ELSE 'Unknown' END,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,NULL
 FROM resource_model_list_claims m LEFT JOIN resource_model_list_outcomes o ON o.request_id=m.id
)
SELECT * FROM facts WHERE world_id=? AND created_ms>=? AND created_ms<? AND (? IS NULL OR connection_id=?) AND (? IS NULL OR model_id=?) ORDER BY created_ms DESC,id DESC
"#;

pub(super) fn quantity(
    e: &serde_json::Value,
    key: &str,
) -> Result<(Option<String>, Option<String>), Error> {
    if e[key].is_null() {
        return Ok((None, None));
    }
    let n = e[key]["tokens"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or(Error::Storage)?;
    let source = e[key]["source"]
        .as_str()
        .filter(|s| matches!(*s, "Reported" | "Tokenizer" | "ConservativeEstimate"))
        .ok_or(Error::Storage)?;
    Ok((Some(n.to_string()), Some(source.to_owned())))
}
pub(super) fn optional_count(e: &serde_json::Value, key: &str) -> Result<Option<String>, Error> {
    if e["reported"][key].is_null() {
        return Ok(None);
    }
    e["reported"][key]
        .as_i64()
        .filter(|n| *n >= 0)
        .map(|n| Some(n.to_string()))
        .ok_or(Error::Storage)
}
fn project(r: sqlx::sqlite::SqliteRow) -> Result<UsageRow, Error> {
    let category: String = r.get("category");
    let generation = category == "Generation";
    let transmission = match r.get::<String, _>("transmission").as_str() {
        "Sent" => "Sent",
        "Unknown" => "Unknown",
        "Unsent" => "Unsent",
        "Reserved" => "Reserved",
        _ => return Err(Error::Storage),
    };
    let evidence: serde_json::Value = r
        .get::<Option<String>, _>("evidence")
        .map(|s| serde_json::from_str(&s).map_err(|_| Error::Storage))
        .transpose()?
        .unwrap_or(serde_json::Value::Null);
    let (input, input_source) = quantity(&evidence, "input")?;
    let (output, output_source) = quantity(&evidence, "output")?;
    let total = r
        .get::<Option<i64>, _>("total")
        .map(|n| {
            if n >= 0 {
                Ok(n.to_string())
            } else {
                Err(Error::Storage)
            }
        })
        .transpose()?;
    let usage_status = if !generation {
        "Metadata"
    } else if matches!(transmission, "Reserved" | "Unsent") {
        "NotGenerated"
    } else if total.is_none() {
        "Unknown"
    } else if input.is_none() || output.is_none() {
        "Partial"
    } else if input_source.as_deref() == Some("Reported")
        && output_source.as_deref() == Some("Reported")
    {
        "Measured"
    } else {
        "Estimated"
    };
    Ok(UsageRow {
        request_id: r.get("id"),
        generation_timeout_ms: r.get("timeout_ms"),
        generation_elapsed_ms: r.get("elapsed_ms"),
        generation_transport_failure: r.get("transport_failure"),
        decision_failure: crate::resource_decision_contract::DecisionFailure::stored(
            r.get("decision_code"),
            r.get("decision_field"),
        ),
        decision_turn_id: r.get("decision_turn_id"),
        world_id: r.get("world_id"),
        period_id: r.get("period_id"),
        accepted_ms: r.get::<i64, _>("created_ms").to_string(),
        category,
        purpose: r.get("purpose"),
        scope: r.get("scope"),
        connection_id: r.try_get("connection_id").map_err(storage)?,
        connection_name: r.try_get("connection_name").map_err(storage)?,
        model_id: r.get("model_id"),
        model_name: r.get("model_name"),
        transmission,
        usage_status,
        input,
        output,
        total: total.clone(),
        count_towards_world_budget: r.get("count_towards_world_budget"),
        budget_charged: r
            .get::<Option<i64>, _>("budget_charged")
            .map(|n| n.to_string()),
        input_source,
        output_source,
        cached_input: optional_count(&evidence, "cachedInput")?,
        reasoning_output: optional_count(&evidence, "reasoningOutput")?,
        settlement: if !generation {
            "NotApplicable"
        } else if total.is_some() && r.get::<bool, _>("unsettled") {
            "Pending"
        } else if total.is_some() {
            "Settled"
        } else {
            "Unresolved"
        },
    })
}

#[derive(Default)]
struct Totals {
    requests: u128,
    metadata: u128,
    transmission_unknown: u128,
    unknown: u128,
    measured: u128,
    estimated: u128,
    partial: u128,
    input: u128,
    output: u128,
    total: u128,
    cached_input: Option<u128>,
    reasoning_output: Option<u128>,
    budget_charged: u128,
    budget_excluded: u128,
}
type GroupKey = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);
pub(super) fn add(n: &mut u128, value: u128) -> Result<(), Error> {
    *n = n.checked_add(value).ok_or(Error::Overflow)?;
    Ok(())
}
fn subtotal(n: &mut u128, value: &Option<String>) -> Result<(), Error> {
    if let Some(s) = value {
        add(n, s.parse().map_err(|_| Error::Storage)?)?;
    }
    Ok(())
}
fn reported_subtotal(n: &mut Option<u128>, value: &Option<String>) -> Result<(), Error> {
    if let Some(s) = value {
        add(n.get_or_insert(0), s.parse().map_err(|_| Error::Storage)?)?;
    }
    Ok(())
}
fn accumulate(t: &mut Totals, r: &UsageRow) -> Result<(), Error> {
    let sent = matches!(r.transmission, "Sent" | "Unknown");
    if sent {
        if r.category == "Generation" {
            add(&mut t.requests, 1)?;
        } else {
            add(&mut t.metadata, 1)?;
        }
        if r.transmission == "Unknown" {
            add(&mut t.transmission_unknown, 1)?;
        }
    }
    match r.usage_status {
        "Unknown" => add(&mut t.unknown, 1)?,
        "Measured" => add(&mut t.measured, 1)?,
        "Estimated" => add(&mut t.estimated, 1)?,
        "Partial" => add(&mut t.partial, 1)?,
        _ => {}
    }
    subtotal(&mut t.input, &r.input)?;
    subtotal(&mut t.output, &r.output)?;
    subtotal(&mut t.total, &r.total)?;
    reported_subtotal(&mut t.cached_input, &r.cached_input)?;
    reported_subtotal(&mut t.reasoning_output, &r.reasoning_output)?;
    subtotal(&mut t.budget_charged, &r.budget_charged)?;
    if r.count_towards_world_budget == Some(false) {
        subtotal(&mut t.budget_excluded, &r.total)?;
    }
    Ok(())
}
pub(super) fn csv_field(text: &str) -> String {
    let first = text
        .trim_start_matches(|c: char| c.is_whitespace() || c.is_control())
        .chars()
        .next();
    let prefix = if matches!(first, Some('=' | '+' | '-' | '@')) {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", text.replace('"', "\"\""))
}
fn csv_row(r: &UsageRow) -> String {
    [
        r.request_id.as_str(),
        &r.world_id,
        r.period_id.as_deref().unwrap_or(""),
        &r.accepted_ms,
        &r.category,
        &r.scope,
        &r.connection_id,
        &r.connection_name,
        r.model_id.as_deref().unwrap_or(""),
        r.model_name.as_deref().unwrap_or(""),
        r.transmission,
        r.usage_status,
        r.input.as_deref().unwrap_or(""),
        r.output.as_deref().unwrap_or(""),
        r.total.as_deref().unwrap_or(""),
        r.count_towards_world_budget
            .map_or("", |value| if value { "true" } else { "false" }),
        r.budget_charged.as_deref().unwrap_or(""),
        r.input_source.as_deref().unwrap_or(""),
        r.output_source.as_deref().unwrap_or(""),
        r.cached_input.as_deref().unwrap_or(""),
        r.reasoning_output.as_deref().unwrap_or(""),
        r.settlement,
    ]
    .map(csv_field)
    .join(",")
        + "\r\n"
}
impl ResourceLedger {
    async fn scan_usage(
        &self,
        query: &UsageQuery,
        mut consume: impl FnMut(UsageRow) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let (from, to) = query.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        {
            let mut rows = sqlx::query(SQL)
                .bind(&query.world_id)
                .bind(from)
                .bind(to)
                .bind(&query.connection_id)
                .bind(&query.connection_id)
                .bind(&query.model_id)
                .bind(&query.model_id)
                .fetch(&mut *tx);
            while let Some(row) = std::future::poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
                consume(project(row.map_err(storage)?)?)?;
            }
        }
        tx.commit().await.map_err(storage)?;
        Ok(())
    }
    pub async fn usage_report(&self, query: &UsageQuery) -> Result<UsageReport, Error> {
        let mut groups: BTreeMap<GroupKey, Totals> = BTreeMap::new();
        let mut rows = Vec::new();
        let mut count = 0_u128;
        let start = u128::from(query.page) * u128::from(query.page_size);
        self.scan_usage(query, |row| {
            let key = (
                row.category.clone(),
                row.scope.clone(),
                row.connection_id.clone(),
                row.connection_name.clone(),
                row.model_id.clone(),
                row.model_name.clone(),
                row.purpose.clone(),
            );
            if groups.len() >= 4096 && !groups.contains_key(&key) {
                return Err(Error::InvalidInput);
            }
            accumulate(groups.entry(key).or_default(), &row)?;
            if count >= start && count < start + u128::from(query.page_size) {
                rows.push(row);
            }
            add(&mut count, 1)
        })
        .await?;
        let mut known_total = 0;
        let mut budget_charged = 0;
        let mut budget_excluded = 0;
        for group in groups.values() {
            add(&mut known_total, group.total)?;
            add(&mut budget_charged, group.budget_charged)?;
            add(&mut budget_excluded, group.budget_excluded)?;
        }
        let groups = groups
            .into_iter()
            .map(
                |(
                    (
                        category,
                        scope,
                        connection_id,
                        connection_name,
                        model_id,
                        model_name,
                        purpose,
                    ),
                    t,
                )| {
                    UsageGroup {
                        category,
                        purpose,
                        scope,
                        connection_id,
                        connection_name,
                        model_id,
                        model_name,
                        requests: t.requests.to_string(),
                        metadata_requests: t.metadata.to_string(),
                        transmission_unknown: t.transmission_unknown.to_string(),
                        usage_unknown: t.unknown.to_string(),
                        measured: t.measured.to_string(),
                        estimated: t.estimated.to_string(),
                        partial: t.partial.to_string(),
                        input: t.input.to_string(),
                        output: t.output.to_string(),
                        total: t.total.to_string(),
                        cached_input: t.cached_input.map(|n| n.to_string()),
                        reasoning_output: t.reasoning_output.map(|n| n.to_string()),
                        budget_charged: t.budget_charged.to_string(),
                        budget_excluded: t.budget_excluded.to_string(),
                    }
                },
            )
            .collect();
        Ok(UsageReport {
            rows,
            groups,
            row_count: count.to_string(),
            known_total: known_total.to_string(),
            budget_charged: budget_charged.to_string(),
            budget_excluded: budget_excluded.to_string(),
        })
    }
    pub async fn usage_csv(&self, query: &UsageQuery) -> Result<Vec<u8>, Error> {
        let mut csv = String::from("\u{feff}");
        csv.push_str(
            &[
                "requestId",
                "worldId",
                "periodId",
                "acceptedUtcMs",
                "category",
                "scope",
                "connectionId",
                "connectionName",
                "modelId",
                "modelName",
                "transmission",
                "usageStatus",
                "input",
                "output",
                "total",
                "countTowardsWorldBudget",
                "budgetCharged",
                "inputSource",
                "outputSource",
                "cachedInput",
                "reasoningOutput",
                "settlement",
            ]
            .map(csv_field)
            .join(","),
        );
        csv.push_str("\r\n");
        self.scan_usage(query, |row| {
            let line = csv_row(&row);
            if csv.len() + line.len() > 32 * 1024 * 1024 {
                return Err(Error::InvalidInput);
            }
            csv.push_str(&line);
            Ok(())
        })
        .await?;
        Ok(csv.into_bytes())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn usage_history_reads_observation_and_companion_without_changing_legacy_totals() {
        use crate::resource_ledger::usage_history::UsageHistoryQuery;
        let (store, world_id) = fixture_with_purposes(true).await;
        let ledger = store.resources();
        let filters = serde_json::json!({
            "worldId": world_id, "fromMs": "1000", "toMs": "1003",
            "connectionId": null, "modelId": null, "kind": null
        });
        let report = ledger
            .read_usage_history(&UsageHistoryQuery {
                filter: serde_json::from_value(filters.clone()).unwrap(),
                after: None,
                search_id: None,
            })
            .await
            .unwrap();
        let result = serde_json::to_value(report).unwrap();
        assert_eq!(result["totals"]["known"], "15");
        assert_eq!(result["totals"]["missing"], "1");
        assert_eq!(result["totals"]["transmissionUnknown"], "1");
        assert_eq!(result["rowCount"], "3");
        assert_eq!(
            result["points"].as_array().unwrap().last().unwrap()["known"],
            "15"
        );
        let mut legacy = filters;
        let args = legacy.as_object_mut().unwrap();
        args.remove("kind");
        args.insert("page".into(), 0.into());
        args.insert("pageSize".into(), 10.into());
        assert_eq!(
            ledger
                .usage_report(&serde_json::from_value(legacy).unwrap())
                .await
                .unwrap()
                .known_total,
            "15"
        );
    }

    async fn fixture() -> (crate::generation2::Generation2Store, String) {
        fixture_with_purposes(false).await
    }

    async fn fixture_with_purposes(split: bool) -> (crate::generation2::Generation2Store, String) {
        let (store, draft) = crate::resource_gateway::tests::fixture().await;
        let world = draft.world_id().to_owned();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world,
                0,
                WorldConfiguration {
                    policy: Policy::Capped {
                        capacity: 1000,
                        cycle: Cycle::Manual,
                    },
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let period = store
            .resources()
            .world(&world)
            .await
            .unwrap()
            .unwrap()
            .period_id;
        let identity = serde_json::json!({"connectionId":"10000000-0000-0000-0000-000000000001", "connectionName":"=Original,接続\"", "modelId":"model-original", "modelName":"Original Model", "payloadSha256":"PRIVATE_HASH", "reason":"PRIVATE_REASON", "apiKey":"PRIVATE_KEY"}).to_string();
        for (i, claimed, headers, total, unsent) in [
            (0, true, true, Some(15), false),
            (1, true, true, None, false),
            (2, true, false, None, false),
            (3, true, false, None, true),
            (4, false, false, None, false),
        ] {
            let id = format!("20000000-0000-0000-0000-{i:012}");
            let pool = &store.resources().pool;
            let purpose = if split && i == 0 {
                "Decision"
            } else {
                "Stamina"
            };
            sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?, ?, ?, ?, 'World',?,1,?,50,50,100,'VerifiedEnvelope',?)").bind(&id).bind(&id).bind(&world).bind(&period).bind(purpose).bind(&identity).bind(1000+i).execute(pool).await.unwrap();
            sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'World')")
                .bind(&id)
                .execute(pool)
                .await
                .unwrap();
            if claimed {
                sqlx::query("INSERT INTO resource_send_intents VALUES(?,1000)")
                    .bind(&id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query(
                    "INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,1000)",
                )
                .bind(&id)
                .execute(pool)
                .await
                .unwrap();
            }
            if headers {
                sqlx::query("INSERT INTO resource_header_facts VALUES(?,200)")
                    .bind(&id)
                    .execute(pool)
                    .await
                    .unwrap();
            }
            if headers {
                sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Response')")
                    .bind(&id)
                    .execute(pool)
                    .await
                    .unwrap();
                let evidence = if total.is_some() {
                    serde_json::json!({"input":{"tokens":10,"source":"Reported"},"output":{"tokens":5,"source":"Reported"},"reported":{"cachedInput":3,"reasoningOutput":2},"private":"PRIVATE_BODY"})
                } else {
                    serde_json::json!({"input":null,"output":null,"reported":null})
                };
                sqlx::query("INSERT INTO resource_usage_facts VALUES(?,?,?,?)")
                    .bind(&id)
                    .bind(if total.is_some() { "Known" } else { "Unknown" })
                    .bind(total)
                    .bind(evidence.to_string())
                    .execute(pool)
                    .await
                    .unwrap();
            }
            if let Some(total) = total {
                sqlx::query("INSERT INTO resource_account_receipts VALUES(?,'World',?,?,100,0)")
                    .bind(&id)
                    .bind(total)
                    .bind(total)
                    .execute(pool)
                    .await
                    .unwrap();
            }
            if unsent {
                sqlx::query("INSERT INTO resource_unsent_receipts VALUES(?,100)")
                    .bind(&id)
                    .execute(pool)
                    .await
                    .unwrap();
            }
        }
        (store, world)
    }
    #[tokio::test]
    async fn half_open_report_separates_transmission_usage_unknown_and_never_leaks_identity() {
        let (store, world) = fixture().await;
        let query = UsageQuery {
            world_id: world,
            from_ms: "1000".into(),
            to_ms: "1005".into(),
            connection_id: None,
            model_id: None,
            page: 0,
            page_size: 2,
        };
        let report = store.resources().usage_report(&query).await.unwrap();
        assert_eq!(report.rows.len(), 2);
        assert_eq!(report.row_count, "5");
        assert_eq!(report.groups.len(), 1);
        let g = &report.groups[0];
        assert_eq!(g.requests, "3");
        assert_eq!(g.transmission_unknown, "1");
        assert_eq!(g.usage_unknown, "2");
        assert_eq!(g.input, "10");
        assert_eq!(g.output, "5");
        assert_eq!(g.total, "15");
        assert_eq!(g.connection_name, "=Original,接続\"");
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("PRIVATE"));
        let csv = store.resources().usage_csv(&query).await.unwrap();
        let csv = String::from_utf8(csv).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("\"'=Original,接続\"\"\""));
        assert!(!csv.contains("PRIVATE"));
        assert!(!csv.lines().next().unwrap().contains("\"held\""));
        assert_eq!(csv.matches("\r\n").count(), 6);
        let boundary = UsageQuery {
            from_ms: "1004".into(),
            to_ms: "1005".into(),
            ..query.clone()
        };
        let report = store.resources().usage_report(&boundary).await.unwrap();
        assert_eq!(report.row_count, "1");
        assert_eq!(report.groups[0].requests, "0");
        let bad = UsageQuery {
            from_ms: "1005".into(),
            ..boundary
        };
        assert!(matches!(
            store.resources().usage_report(&bad).await,
            Err(Error::InvalidInput)
        ));
        store.close().await;
    }
    #[tokio::test]
    async fn usage_groups_compare_purposes_across_pages_without_zero_filling() {
        let (store, world) = fixture_with_purposes(true).await;
        let query = UsageQuery {
            world_id: world,
            from_ms: "1000".into(),
            to_ms: "1005".into(),
            connection_id: None,
            model_id: Some("model-original".into()),
            page: 0,
            page_size: 1,
        };
        let report = store.resources().usage_report(&query).await.unwrap();
        let value = serde_json::to_value(&report).unwrap();
        assert_eq!(value["rows"].as_array().unwrap().len(), 1);
        assert_eq!(value["groups"].as_array().unwrap().len(), 2);
        assert_eq!(value["groups"][0]["purpose"], "Decision");
        assert_eq!(value["groups"][0]["total"], "15");
        assert_eq!(value["groups"][0]["cachedInput"], "3");
        assert_eq!(value["groups"][0]["reasoningOutput"], "2");
        assert_eq!(value["groups"][1]["purpose"], "Stamina");
        assert_eq!(value["groups"][1]["usageUnknown"], "2");
        assert_eq!(value["groups"][1]["cachedInput"], serde_json::Value::Null);
        let next = store
            .resources()
            .usage_report(&UsageQuery {
                page: 4,
                ..query.clone()
            })
            .await
            .unwrap();
        let next = serde_json::to_value(&next).unwrap();
        assert_eq!(next["groups"], value["groups"]);
        assert_eq!(next["rows"][0]["purpose"], "Decision");
        let limited = store
            .resources()
            .usage_report(&UsageQuery {
                from_ms: "1001".into(),
                ..query
            })
            .await
            .unwrap();
        assert_eq!(limited.groups.len(), 1);
        assert_eq!(limited.known_total, "0");
        store.close().await;
    }

    #[test]
    fn csv_quotes_controls_and_formula_prefixes_without_changing_valid_counters() {
        for text in ["=1+2", " \t@SUM(1)", "\r\n-42", "+cmd"] {
            assert!(csv_field(text).starts_with("\"'"));
        }
        assert_eq!(csv_field("123"), "\"123\"");
        assert_eq!(csv_field("a\"b\nc"), "\"a\"\"b\nc\"");
    }
    #[tokio::test]
    async fn metadata_tokens_are_not_generation_usage_and_filters_bind_exact_ids() {
        let (store, world) = fixture().await;
        let ledger = store.resources();
        let period = ledger.world(&world).await.unwrap().unwrap().period_id;
        let connection = "10000000-0000-0000-0000-000000000001";
        let identity=serde_json::json!({"connectionId":connection,"connectionName":"Frozen Count","modelId":"model-count","modelName":"Frozen Model","private":"PRIVATE_COUNT"}).to_string();
        for (id, scope, headers, status) in [
            ("count-a", "World", true, "Complete"),
            ("count-b", "ConnectionTest", false, "Failed"),
            ("count-c", "World", false, "NotDispatched"),
        ] {
            sqlx::query("INSERT INTO resource_metadata_counts VALUES(?,?,?, ?,?,100,'session',0,1002,0,1000)").bind(id).bind(format!("generation-{id}")).bind(&identity).bind("a".repeat(64)).bind("b".repeat(64)).execute(&ledger.pool).await.unwrap();
            sqlx::query("INSERT INTO resource_metadata_context VALUES(?,?,?,?)")
                .bind(id)
                .bind(&world)
                .bind(if scope == "World" {
                    Some(&period)
                } else {
                    None
                })
                .bind(scope)
                .execute(&ledger.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO resource_metadata_claims VALUES(?,1002)")
                .bind(id)
                .execute(&ledger.pool)
                .await
                .unwrap();
            if headers {
                sqlx::query("INSERT INTO resource_metadata_headers VALUES(?,200)")
                    .bind(id)
                    .execute(&ledger.pool)
                    .await
                    .unwrap();
            }
            sqlx::query("INSERT INTO resource_metadata_completions VALUES(?,?,?)")
                .bind(id)
                .bind(status)
                .bind(if status == "Complete" {
                    Some(37_i64)
                } else {
                    None
                })
                .execute(&ledger.pool)
                .await
                .unwrap();
        }
        let query = UsageQuery {
            world_id: world,
            from_ms: "1000".into(),
            to_ms: "1005".into(),
            connection_id: Some(connection.into()),
            model_id: Some("model-count".into()),
            page: 0,
            page_size: 100,
        };
        let before: i64 = sqlx::query_scalar("SELECT total_changes()")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
        let report = ledger.usage_report(&query).await.unwrap();
        let csv = ledger.usage_csv(&query).await.unwrap();
        let after: i64 = sqlx::query_scalar("SELECT total_changes()")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
        assert_eq!(
            before, after,
            "queries must not recover, write or read domain clock"
        );
        assert_eq!(report.row_count, "3");
        assert_eq!(report.groups.len(), 2);
        assert!(report.rows.iter().all(|r| r.input.is_none()
            && r.output.is_none()
            && r.total.is_none()
            && r.usage_status == "Metadata"));
        assert!(report
            .groups
            .iter()
            .all(|g| g.requests == "0" && g.total == "0"));
        assert_eq!(
            report
                .groups
                .iter()
                .map(|g| g.metadata_requests.parse::<u32>().unwrap())
                .sum::<u32>(),
            2
        );
        assert!(!String::from_utf8(csv).unwrap().contains("PRIVATE"));
        let empty = UsageQuery {
            connection_id: Some(uuid::Uuid::new_v4().to_string()),
            ..query
        };
        assert_eq!(ledger.usage_report(&empty).await.unwrap().row_count, "0");
        store.close().await;
    }
    #[test]
    fn subtotals_exceed_i64_without_rounding_and_overflow_fails_closed() {
        let mut total = 0;
        for _ in 0..2 {
            subtotal(&mut total, &Some(i64::MAX.to_string())).unwrap();
        }
        assert_eq!(total.to_string(), "18446744073709551614");
        let mut maximum = u128::MAX;
        assert!(matches!(add(&mut maximum, 1), Err(Error::Overflow)));
    }
}
