//! Recorded usage by acceptance time. All inputs are read from the existing ledgers.
use super::{
    usage_report::{add, csv_field, optional_count, quantity, UsageQuery},
    *,
};
use sqlx::sqlite::{SqlitePoolOptions, SqliteRow};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

const PAGE_SIZE: usize = 50;
const SCAN_BATCH_SIZE: usize = 1024;
const GRAPH_BUCKETS: i128 = 240;
const CSV_LIMIT: usize = 32 * 1024 * 1024;
const SQL: &str = include_str!("usage_history.sql");

/// Serializes history scans only. The shared pool still serves normal reads
/// and writes while each scan projects its current batch outside the pool.
#[derive(Default)]
pub(super) struct HistoryReadGate {
    scan: tokio::sync::Mutex<()>,
    connection_generation: Arc<AtomicU64>,
}
impl HistoryReadGate {
    pub(super) fn pool_options(&self) -> SqlitePoolOptions {
        let generation = Arc::clone(&self.connection_generation);
        SqlitePoolOptions::new().after_connect(move |_, _| {
            let generation = Arc::clone(&generation);
            Box::pin(async move {
                generation.fetch_add(1, Ordering::Relaxed);
                Ok(())
            })
        })
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct HistoryStamp {
    connection: u64,
    changes: i64,
    data_version: i64,
}
impl HistoryStamp {
    async fn read(ledger: &ResourceLedger, conn: &mut SqliteConnection) -> Result<Self, Error> {
        // Both values are connection-local. A replaced pool connection must
        // invalidate the scan even if its counters happen to be the same.
        // Reading the store identity pins the snapshot in this transaction
        // before comparing the connection's SQLite write counters.
        let (changes, data_version) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT total_changes(), (SELECT data_version FROM pragma_data_version)
             FROM resource_store_identity WHERE singleton=1",
        )
        .fetch_one(conn)
        .await
        .map_err(storage)?;
        Ok(Self {
            connection: ledger
                .usage_history_reads
                .connection_generation
                .load(Ordering::Relaxed),
            changes,
            data_version,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum UsageKind {
    Observation,
    Companion,
    Evaluation,
    Metadata,
    Other,
}
impl UsageKind {
    fn name(&self) -> &'static str {
        match self {
            Self::Observation => "Observation",
            Self::Companion => "Companion",
            Self::Evaluation => "Evaluation",
            Self::Metadata => "Metadata",
            Self::Other => "Other",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageHistoryFilter {
    world_id: String,
    from_ms: String,
    to_ms: String,
    connection_id: Option<String>,
    model_id: Option<String>,
    kind: Option<UsageKind>,
}
impl UsageHistoryFilter {
    fn validate(&self) -> Result<(i64, i64), Error> {
        UsageQuery {
            world_id: self.world_id.clone(),
            from_ms: self.from_ms.clone(),
            to_ms: self.to_ms.clone(),
            connection_id: self.connection_id.clone(),
            model_id: self.model_id.clone(),
            page: 0,
            page_size: PAGE_SIZE as u16,
        }
        .validate()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Position {
    accepted_ms: String,
    category: String,
    id: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UsageHistoryCursor {
    filter: UsageHistoryFilter,
    position: Position,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsageHistoryQuery {
    pub filter: UsageHistoryFilter,
    pub after: Option<UsageHistoryCursor>,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
struct Attribution {
    kind: String,
    purpose: String,
    connection_id: Option<String>,
    connection_name: Option<String>,
    profile_id: Option<String>,
    model_id: Option<String>,
    model_name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryRow {
    accepted_ms: String,
    #[serde(flatten)]
    attribution: Attribution,
    place_id: Option<String>,
    place_name: Option<String>,
    place_scope: String,
    transmission: String,
    usage_state: &'static str,
    total_source: Option<&'static str>,
    settlement: String,
    input: Option<String>,
    output: Option<String>,
    total: Option<String>,
    input_source: Option<String>,
    output_source: Option<String>,
    cached_input: Option<String>,
    reasoning_output: Option<String>,
}
impl HistoryRow {
    fn project(r: &SqliteRow, accepted_ms: String) -> Result<Self, Error> {
        let evidence = r
            .try_get::<Option<String>, _>("evidence")
            .map_err(storage)?
            .map(|s| serde_json::from_str(&s).map_err(|_| Error::Storage))
            .transpose()?
            .unwrap_or(serde_json::Value::Null);
        let transmission: String = r.try_get("transmission").map_err(storage)?;
        let attribution = Attribution {
            kind: r.try_get("kind").map_err(storage)?,
            purpose: r.try_get("purpose").map_err(storage)?,
            connection_id: r.try_get("connection_id").map_err(storage)?,
            connection_name: r.try_get("connection_name").map_err(storage)?,
            profile_id: r.try_get("profile_id").map_err(storage)?,
            model_id: r.try_get("model_id").map_err(storage)?,
            model_name: r.try_get("model_name").map_err(storage)?,
        };
        let metadata = attribution.kind == "Metadata";
        let not_generated = matches!(transmission.as_str(), "Unsent" | "Reserved");
        let (input, input_source, output, output_source, total, cached_input, reasoning_output) =
            if metadata || not_generated {
                (None, None, None, None, None, None, None)
            } else {
                let (input, input_source) = quantity(&evidence, "input")?;
                let (output, output_source) = quantity(&evidence, "output")?;
                let total = r
                    .try_get::<Option<i64>, _>("total")
                    .map_err(storage)?
                    .map(|n| {
                        u64::try_from(n)
                            .map(|n| n.to_string())
                            .map_err(|_| Error::Storage)
                    })
                    .transpose()?;
                (
                    input,
                    input_source,
                    output,
                    output_source,
                    total,
                    optional_count(&evidence, "cachedInput")?,
                    optional_count(&evidence, "reasoningOutput")?,
                )
            };
        let total_source = if let Some(total) = &total {
            let saved: Option<String> = r.try_get("total_source").map_err(storage)?;
            let estimated = [&input_source, &output_source].into_iter().any(|source| {
                matches!(
                    source.as_deref(),
                    Some("Tokenizer" | "ConservativeEstimate")
                )
            });
            let measured_components = input_source.as_deref() == Some("Reported")
                && output_source.as_deref() == Some("Reported");
            let reported_total = r.try_get::<bool, _>("postpaid").map_err(storage)?
                && evidence["reported"]["total"]
                    .as_i64()
                    .is_some_and(|n| n.to_string() == *total);
            Some(match saved.as_deref() {
                Some("Statement") => "Statement",
                Some("Estimated") => "Estimated",
                Some("Unrecorded") => "Unrecorded",
                _ if input.is_some() && output.is_some() && estimated => "Estimated",
                _ if measured_components || reported_total => "Reported",
                _ => "Unrecorded",
            })
        } else {
            None
        };
        let usage_state = if metadata {
            "Metadata"
        } else if not_generated {
            "NotGenerated"
        } else if input.is_some() && output.is_some() && total.is_some() {
            "Known"
        } else if total.is_some() || input.is_some() || output.is_some() {
            "Partial"
        } else if transmission == "Response" {
            "Missing"
        } else {
            "Unresolved"
        };
        Ok(Self {
            accepted_ms,
            attribution,
            place_id: r.try_get("place_id").map_err(storage)?,
            place_name: r.try_get("place_name").map_err(storage)?,
            place_scope: r.try_get("place_scope").map_err(storage)?,
            transmission,
            usage_state,
            total_source,
            settlement: r.try_get("settlement").map_err(storage)?,
            input,
            output,
            total,
            input_source,
            output_source,
            cached_input,
            reasoning_output,
        })
    }

    fn csv(&self, world: &str) -> String {
        let a = &self.attribution;
        [
            self.accepted_ms.as_str(),
            world,
            self.place_id.as_deref().unwrap_or(""),
            self.place_name.as_deref().unwrap_or(""),
            &self.place_scope,
            &a.kind,
            &a.purpose,
            a.connection_id.as_deref().unwrap_or(""),
            a.connection_name.as_deref().unwrap_or(""),
            a.profile_id.as_deref().unwrap_or(""),
            a.model_id.as_deref().unwrap_or(""),
            a.model_name.as_deref().unwrap_or(""),
            &self.transmission,
            self.usage_state,
            self.total_source.unwrap_or(""),
            &self.settlement,
            self.input.as_deref().unwrap_or(""),
            self.output.as_deref().unwrap_or(""),
            self.total.as_deref().unwrap_or(""),
            self.input_source.as_deref().unwrap_or(""),
            self.output_source.as_deref().unwrap_or(""),
            self.cached_input.as_deref().unwrap_or(""),
            self.reasoning_output.as_deref().unwrap_or(""),
        ]
        .map(csv_field)
        .join(",")
            + "\r\n"
    }
}

#[derive(Clone, Copy, Default)]
struct Count(u128);
impl Serialize for Count {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryTotals {
    known: Option<Count>,
    reported: Count,
    statement: Count,
    estimated: Count,
    unrecorded: Count,
    requests: Count,
    metadata: Count,
    missing: Count,
    partial: Count,
    unresolved: Count,
    transmission_unknown: Count,
}
impl HistoryTotals {
    fn accumulate(&mut self, row: &HistoryRow, total: Option<u128>) -> Result<(), Error> {
        if row.usage_state != "NotGenerated"
            && !matches!(row.transmission.as_str(), "Unsent" | "Reserved")
        {
            if row.usage_state == "Metadata" {
                add(&mut self.metadata.0, 1)?;
            } else {
                add(&mut self.requests.0, 1)?;
            }
        }
        if matches!(
            row.transmission.as_str(),
            "Unknown" | "Interrupted" | "Headers"
        ) {
            add(&mut self.transmission_unknown.0, 1)?;
        }
        match row.usage_state {
            "Missing" => add(&mut self.missing.0, 1)?,
            "Partial" => add(&mut self.partial.0, 1)?,
            "Unresolved" => add(&mut self.unresolved.0, 1)?,
            _ => (),
        }
        if let Some(value) = total {
            let source = match row.total_source {
                Some("Reported") => &mut self.reported,
                Some("Statement") => &mut self.statement,
                Some("Estimated") => &mut self.estimated,
                _ => &mut self.unrecorded,
            };
            add(&mut source.0, value)?;
            add(&mut self.known.get_or_insert_default().0, value)?;
        }
        Ok(())
    }
    fn point(&self, at: i64) -> Result<HistoryPoint, Error> {
        let mut confirmed = self.reported;
        add(&mut confirmed.0, self.statement.0)?;
        Ok(HistoryPoint {
            accepted_ms: at.to_string(),
            known: self.known.unwrap_or_default(),
            confirmed,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPoint {
    accepted_ms: String,
    known: Count,
    confirmed: Count,
}
#[derive(Serialize)]
struct HistoryGroup {
    #[serde(flatten)]
    attribution: Attribution,
    totals: HistoryTotals,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageHistoryReport {
    rows: Vec<HistoryRow>,
    groups: Vec<HistoryGroup>,
    totals: HistoryTotals,
    points: Vec<HistoryPoint>,
    row_count: Count,
    next: Option<UsageHistoryCursor>,
    companion_available: bool,
}

impl ResourceLedger {
    async fn scan_usage_history(
        &self,
        filter: &UsageHistoryFilter,
        (from, to): (i64, i64),
        mut consume: impl FnMut(Position, HistoryRow, i64) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let mut state = None;
        let (mut at, mut category, mut id) = (from, String::new(), String::new());
        loop {
            let mut tx = self.pool.begin().await.map_err(storage)?;
            let stamp = HistoryStamp::read(self, &mut tx).await?;
            let live = match state {
                Some((origin, live)) if stamp == origin => live,
                Some(_) => return Err(Error::Conflict),
                None => {
                    let live = usage_history_world(&mut tx, filter).await?;
                    state = Some((stamp, live));
                    live
                }
            };
            let batch = sqlx::query(SQL)
                .bind(&filter.world_id)
                .bind(at)
                .bind(to)
                .bind(&filter.connection_id)
                .bind(&filter.model_id)
                .bind(filter.kind.as_ref().map(UsageKind::name))
                .bind(live)
                .bind(&category)
                .bind(&id)
                .bind(SCAN_BATCH_SIZE as i64)
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?;
            tx.commit().await.map_err(storage)?;

            let complete = batch.len() < SCAN_BATCH_SIZE;
            if let Some(last) = batch.last() {
                at = last.try_get("accepted_ms").map_err(storage)?;
                category = last.try_get("category").map_err(storage)?;
                id = last.try_get("id").map_err(storage)?;
            }
            for record in batch {
                if record
                    .try_get::<bool, _>("matches_filter")
                    .map_err(storage)?
                {
                    let time: i64 = record.try_get("accepted_ms").map_err(storage)?;
                    let position = Position {
                        accepted_ms: time.to_string(),
                        category: record.try_get("category").map_err(storage)?,
                        id: record.try_get("id").map_err(storage)?,
                    };
                    let row = HistoryRow::project(&record, time.to_string())?;
                    consume(position, row, time)?;
                }
            }
            if complete {
                return Ok(live);
            }
        }
    }

    pub async fn read_usage_history(
        &self,
        query: &UsageHistoryQuery,
    ) -> Result<UsageHistoryReport, Error> {
        let _scan = self.usage_history_reads.scan.lock().await;
        match self.read_usage_history_once(query).await {
            Err(Error::Conflict) => self.read_usage_history_once(query).await,
            result => result,
        }
    }

    async fn read_usage_history_once(
        &self,
        query: &UsageHistoryQuery,
    ) -> Result<UsageHistoryReport, Error> {
        let filter = &query.filter;
        let bounds @ (from, to) = filter.validate()?;
        let mut reached_cursor = query.after.is_none();
        if query
            .after
            .as_ref()
            .is_some_and(|cursor| cursor.filter != *filter || cursor.position.id.len() > 128)
        {
            return Err(Error::InvalidInput);
        }
        let mut totals = HistoryTotals::default();
        let mut groups = BTreeMap::<Attribution, HistoryTotals>::new();
        let mut rows = Vec::new();
        let mut last = None;
        let mut next = None;
        let mut count = Count::default();
        let mut points = vec![totals.point(from)?];
        let mut last_bucket = None;
        let companion_available = self
            .scan_usage_history(filter, bounds, |position, row, at| {
                let value = row
                    .total
                    .as_deref()
                    .map(str::parse)
                    .transpose()
                    .map_err(|_| Error::Storage)?;
                totals.accumulate(&row, value)?;
                if groups.len() >= 4096 && !groups.contains_key(&row.attribution) {
                    return Err(Error::InvalidInput);
                }
                groups
                    .entry(row.attribution.clone())
                    .or_default()
                    .accumulate(&row, value)?;
                add(&mut count.0, 1)?;
                if value.is_some() {
                    let bucket = i128::from(at - from) * GRAPH_BUCKETS / i128::from(to - from);
                    if last_bucket == Some(bucket) {
                        points.pop();
                    }
                    points.push(totals.point(at)?);
                    last_bucket = Some(bucket);
                }
                if reached_cursor {
                    if rows.len() < PAGE_SIZE {
                        last = Some(position);
                        rows.push(row);
                    } else if next.is_none() {
                        next = last.take().map(|position| UsageHistoryCursor {
                            filter: filter.clone(),
                            position,
                        });
                    }
                } else {
                    reached_cursor = query
                        .after
                        .as_ref()
                        .is_some_and(|cursor| cursor.position == position);
                }
                Ok(())
            })
            .await?;
        if !reached_cursor {
            return Err(Error::InvalidInput);
        }
        if totals.known.is_some() {
            points.push(totals.point(to)?);
        } else {
            points.clear();
        }
        Ok(UsageHistoryReport {
            rows,
            totals,
            points,
            next,
            companion_available,
            row_count: count,
            groups: groups
                .into_iter()
                .map(|(attribution, totals)| HistoryGroup {
                    attribution,
                    totals,
                })
                .collect(),
        })
    }

    pub async fn usage_history_csv(&self, filter: &UsageHistoryFilter) -> Result<Vec<u8>, Error> {
        let _scan = self.usage_history_reads.scan.lock().await;
        match self.usage_history_csv_once(filter).await {
            Err(Error::Conflict) => self.usage_history_csv_once(filter).await,
            result => result,
        }
    }

    async fn usage_history_csv_once(&self, filter: &UsageHistoryFilter) -> Result<Vec<u8>, Error> {
        let mut csv = String::from("\u{feff}");
        csv.push_str(
            &[
                "acceptedUtcMs",
                "worldId",
                "placeId",
                "placeName",
                "placeScope",
                "usageKind",
                "purpose",
                "connectionId",
                "connectionName",
                "profileId",
                "modelId",
                "modelName",
                "transmission",
                "usageState",
                "totalSource",
                "settlement",
                "input",
                "output",
                "total",
                "inputSource",
                "outputSource",
                "cachedInput",
                "reasoningOutput",
            ]
            .map(csv_field)
            .join(","),
        );
        csv.push_str("\r\n");
        self.scan_usage_history(filter, filter.validate()?, |_, row, _| {
            let line = row.csv(&filter.world_id);
            if csv.len() + line.len() > CSV_LIMIT {
                return Err(Error::InvalidInput);
            }
            csv.push_str(&line);
            Ok(())
        })
        .await?;
        Ok(csv.into_bytes())
    }
}

async fn usage_history_world(
    conn: &mut SqliteConnection,
    filter: &UsageHistoryFilter,
) -> Result<bool, Error> {
    let live = sqlx::query_scalar::<_, bool>(
        "SELECT r.id IS NULL FROM worlds w LEFT JOIN retired_worlds r ON r.id=w.id
         WHERE w.id=?1 AND (r.id IS NULL OR
           EXISTS(SELECT 1 FROM resource_executions e WHERE e.world_id=w.id) OR
           EXISTS(SELECT 1 FROM resource_metadata_context c WHERE c.world_id=w.id) OR
           EXISTS(SELECT 1 FROM resource_model_list_claims m WHERE m.world_id=w.id))",
    )
    .bind(&filter.world_id)
    .fetch_optional(conn)
    .await
    .map_err(storage)?
    .ok_or(Error::InvalidInput)?;
    if !live && filter.kind == Some(UsageKind::Companion) {
        return Err(Error::InvalidInput);
    }
    Ok(live)
}

#[cfg(test)]
mod tests;
