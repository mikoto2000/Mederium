//! Recorded usage by acceptance time. All inputs are read from the existing ledgers.
use super::{
    usage_report::{add, csv_field, optional_count, quantity, UsageQuery},
    *,
};
use sqlx::sqlite::{SqlitePoolOptions, SqliteRow};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::watch;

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
    display_searches: Mutex<DisplaySearches>,
}
#[derive(Default)]
struct DisplaySearches {
    active: BTreeMap<uuid::Uuid, watch::Sender<bool>>,
    early_cancellations: VecDeque<uuid::Uuid>,
}

struct DisplaySearch<'a> {
    searches: &'a Mutex<DisplaySearches>,
    id: uuid::Uuid,
    cancelled: watch::Receiver<bool>,
}
impl Drop for DisplaySearch<'_> {
    fn drop(&mut self) {
        if let Ok(mut searches) = self.searches.lock() {
            searches.active.remove(&self.id);
        }
    }
}

fn check_search(search: Option<&DisplaySearch<'_>>) -> Result<(), Error> {
    if search.is_some_and(|search| *search.cancelled.borrow()) {
        return Err(Error::GateClosed);
    }
    Ok(())
}

impl HistoryReadGate {
    fn register(&self, id: uuid::Uuid) -> Result<DisplaySearch<'_>, Error> {
        if id.is_nil() {
            return Err(Error::InvalidInput);
        }
        let mut searches = self.display_searches.lock().map_err(|_| Error::Storage)?;
        if let Some(index) = searches
            .early_cancellations
            .iter()
            .position(|value| *value == id)
        {
            searches.early_cancellations.remove(index);
            return Err(Error::GateClosed);
        }
        if searches.active.contains_key(&id) {
            return Err(Error::Conflict);
        }
        let (cancel, cancelled) = watch::channel(false);
        searches.active.insert(id, cancel);
        Ok(DisplaySearch {
            searches: &self.display_searches,
            id,
            cancelled,
        })
    }

    fn cancel(&self, id: uuid::Uuid) -> Result<(), Error> {
        if id.is_nil() {
            return Err(Error::InvalidInput);
        }
        let mut searches = self.display_searches.lock().map_err(|_| Error::Storage)?;
        if let Some(cancel) = searches.active.get(&id) {
            cancel.send_replace(true);
        } else if !searches.early_cancellations.contains(&id) {
            // Cancellation IPC can arrive before its read is registered.
            const EARLY_CANCELLATION_LIMIT: usize = 64;
            if searches.early_cancellations.len() == EARLY_CANCELLATION_LIMIT {
                searches.early_cancellations.pop_front();
            }
            searches.early_cancellations.push_back(id);
        }
        Ok(())
    }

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
    /// `None` selects world-independent ConnectionTest records: usage that
    /// belongs to no world (zeros worlds included).
    world_id: Option<String>,
    from_ms: String,
    to_ms: String,
    connection_id: Option<String>,
    model_id: Option<String>,
    kind: Option<UsageKind>,
}
impl UsageHistoryFilter {
    fn validate(&self) -> Result<(i64, i64), Error> {
        if let Some(world) = &self.world_id {
            uuid(world)?;
        }
        UsageQuery {
            world_id: self.world_id.clone().unwrap_or_default(),
            from_ms: self.from_ms.clone(),
            to_ms: self.to_ms.clone(),
            connection_id: self.connection_id.clone(),
            model_id: self.model_id.clone(),
            page: 0,
            page_size: PAGE_SIZE as u16,
        }
        .validate_bounds()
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
    #[serde(rename = "searchId")]
    pub search_id: Option<uuid::Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelUsageHistory {
    pub cancel_search_id: uuid::Uuid,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum UsageHistoryRequest {
    Read(UsageHistoryQuery),
    Cancel(CancelUsageHistory),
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
}

#[derive(Default)]
struct HistoryBucket {
    latest: i64,
    known: u128,
    confirmed: u128,
}

fn history_points(
    from: i64,
    to: i64,
    buckets: BTreeMap<i128, HistoryBucket>,
) -> Result<Vec<HistoryPoint>, Error> {
    if buckets.is_empty() {
        return Ok(Vec::new());
    }
    let (mut known, mut confirmed) = (Count::default(), Count::default());
    let mut points = vec![HistoryPoint {
        accepted_ms: from.to_string(),
        known,
        confirmed,
    }];
    for bucket in buckets.into_values() {
        add(&mut known.0, bucket.known)?;
        add(&mut confirmed.0, bucket.confirmed)?;
        points.push(HistoryPoint {
            accepted_ms: bucket.latest.to_string(),
            known,
            confirmed,
        });
    }
    points.push(HistoryPoint {
        accepted_ms: to.to_string(),
        known,
        confirmed,
    });
    Ok(points)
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

#[derive(Clone, Copy)]
enum HistorySource {
    Generation,
    Companion,
    InputCount,
    ModelList,
}
impl HistorySource {
    fn name(self) -> &'static str {
        match self {
            Self::Generation => "Generation",
            Self::Companion => "Companion",
            Self::InputCount => "InputCount",
            Self::ModelList => "ModelList",
        }
    }

    fn selected(self, live: bool, kind: Option<&UsageKind>, worldless: bool) -> bool {
        match self {
            Self::Companion => {
                live && !worldless && matches!(kind, None | Some(UsageKind::Companion))
            }
            Self::Generation => matches!(
                kind,
                None | Some(UsageKind::Observation | UsageKind::Evaluation | UsageKind::Other)
            ),
            Self::InputCount | Self::ModelList => matches!(kind, None | Some(UsageKind::Metadata)),
        }
    }

    async fn keys(
        self,
        conn: &mut SqliteConnection,
        world: Option<&str>,
        (from, to): (i64, i64),
        cursor: Option<&ScanKey>,
    ) -> Result<Vec<ScanKey>, Error> {
        // Start the text-key scans at the first possible ID at the inclusive lower
        // bound. On subsequent batches, skip only the row at the saved position.
        let at = cursor.map_or(from, |key| key.at);
        let id = cursor.and_then(|key| key.id.as_deref()).unwrap_or("");
        let previous_row = cursor.map(|key| key.rowid);
        let limit = SCAN_BATCH_SIZE as i64;
        let rows = match self {
            Self::Generation => sqlx::query_as(
                "SELECT rowid, created_ms, id FROM resource_executions
                 WHERE (world_id=?1 OR (?1 IS NULL AND world_id IS NULL))
                   AND (created_ms,id)>=(?2,?3) AND created_ms<?4
                   AND rowid IS NOT ?5
                 ORDER BY created_ms,id LIMIT ?6",
            )
            .bind(world)
            .bind(at)
            .bind(id)
            .bind(to)
            .bind(previous_row)
            .bind(limit)
            .fetch_all(conn)
            .await
            .map_err(storage)?,
            Self::InputCount => sqlx::query_as(
                "SELECT rowid, created_utc_ms, id FROM resource_metadata_counts
                 WHERE (created_utc_ms,id)>=(?1,?2) AND created_utc_ms<?3
                   AND rowid IS NOT ?4
                 ORDER BY created_utc_ms,id LIMIT ?5",
            )
            .bind(at)
            .bind(id)
            .bind(to)
            .bind(previous_row)
            .bind(limit)
            .fetch_all(conn)
            .await
            .map_err(storage)?,
            Self::Companion => {
                // companion_usage_world has an implicit ascending rowid suffix.
                // Seek its same-timestamp remainder, then reverse-scan later
                // timestamps. No sort or repeated prefix scan within a tie.
                let at = cursor.map_or(from - 1, |key| key.at);
                let mut rows = if let Some(cursor) = cursor {
                    sqlx::query_as(
                        "SELECT rowid, used_ms, NULL FROM companion_executions
                         WHERE world_id=?1 AND used_ms=?2 AND rowid<?3
                         ORDER BY rowid DESC LIMIT ?4",
                    )
                    .bind(world)
                    .bind(at)
                    .bind(cursor.rowid)
                    .bind(limit)
                    .fetch_all(&mut *conn)
                    .await
                    .map_err(storage)?
                } else {
                    Vec::new()
                };
                if rows.len() < SCAN_BATCH_SIZE {
                    let later: Vec<_> = sqlx::query_as(
                        "SELECT rowid, used_ms, NULL FROM companion_executions
                         WHERE world_id=?1 AND used_ms>?2 AND used_ms<?3
                         ORDER BY used_ms ASC,rowid DESC LIMIT ?4",
                    )
                    .bind(world)
                    .bind(at)
                    .bind(to)
                    .bind(limit - rows.len() as i64)
                    .fetch_all(conn)
                    .await
                    .map_err(storage)?;
                    rows.extend(later);
                }
                rows
            }
            Self::ModelList => {
                // No world/time index spans all periods for model lists. Cap
                // the raw rowid scan before applying the world/time projection.
                if let Some(cursor) = cursor {
                    sqlx::query_as(
                        "SELECT rowid, created_ms, NULL FROM resource_model_list_claims
                         WHERE rowid>?1 ORDER BY rowid LIMIT ?2",
                    )
                    .bind(cursor.rowid)
                    .bind(limit)
                    .fetch_all(conn)
                    .await
                    .map_err(storage)?
                } else {
                    sqlx::query_as(
                        "SELECT rowid, created_ms, NULL FROM resource_model_list_claims
                         ORDER BY rowid LIMIT ?1",
                    )
                    .bind(limit)
                    .fetch_all(conn)
                    .await
                    .map_err(storage)?
                }
            }
        };
        Ok(rows
            .into_iter()
            .map(|(rowid, at, id)| ScanKey { rowid, at, id })
            .collect())
    }
}

struct ScanKey {
    rowid: i64,
    at: i64,
    id: Option<String>,
}

impl ResourceLedger {
    async fn scan_usage_history(
        &self,
        filter: &UsageHistoryFilter,
        bounds: (i64, i64),
        search: Option<&DisplaySearch<'_>>,
        mut consume: impl FnMut(Position, HistoryRow, i64) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        check_search(search)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let origin = HistoryStamp::read(self, &mut tx).await?;
        let live = usage_history_world(&mut tx, filter).await?;
        tx.commit().await.map_err(storage)?;

        for source in [
            HistorySource::Companion,
            HistorySource::Generation,
            HistorySource::InputCount,
            HistorySource::ModelList,
        ]
        .into_iter()
        .filter(|source| source.selected(live, filter.kind.as_ref(), filter.world_id.is_none()))
        {
            let mut cursor = None;
            loop {
                check_search(search)?;
                let mut tx = self.pool.begin().await.map_err(storage)?;
                check_search(search)?;
                if HistoryStamp::read(self, &mut tx).await? != origin {
                    return Err(Error::Conflict);
                }
                let mut keys = source
                    .keys(&mut tx, filter.world_id.as_deref(), bounds, cursor.as_ref())
                    .await?;
                if keys.is_empty() {
                    tx.commit().await.map_err(storage)?;
                    break;
                }
                let complete = keys.len() < SCAN_BATCH_SIZE;
                let ids = keys.iter().map(|key| key.rowid).collect::<Vec<_>>();
                let keys_json = serde_json::to_string(&ids).map_err(|_| Error::Storage)?;
                let batch = sqlx::query(SQL)
                    .bind(keys_json)
                    .bind(source.name())
                    .bind(filter.world_id.as_deref())
                    .bind(live)
                    .bind(filter.kind.as_ref().map(UsageKind::name))
                    .bind(&filter.connection_id)
                    .bind(&filter.model_id)
                    .bind(bounds.0)
                    .bind(bounds.1)
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(storage)?;
                tx.commit().await.map_err(storage)?;
                check_search(search)?;
                cursor = keys.pop();
                for record in batch {
                    let at: i64 = record.try_get("accepted_ms").map_err(storage)?;
                    let position = Position {
                        accepted_ms: at.to_string(),
                        category: source.name().into(),
                        id: record.try_get("id").map_err(storage)?,
                    };
                    let row = HistoryRow::project(&record, at.to_string())?;
                    consume(position, row, at)?;
                }
                if complete {
                    break;
                }
            }
        }
        check_search(search)?;
        Ok(live)
    }

    pub fn cancel_usage_history(&self, request: CancelUsageHistory) -> Result<(), Error> {
        self.usage_history_reads.cancel(request.cancel_search_id)
    }

    pub async fn read_usage_history(
        &self,
        query: &UsageHistoryQuery,
    ) -> Result<UsageHistoryReport, Error> {
        let mut search = query
            .search_id
            .map(|id| self.usage_history_reads.register(id))
            .transpose()?;
        let lock = self.usage_history_reads.scan.lock();
        let _scan = if let Some(search) = &mut search {
            tokio::select! {
                _ = search.cancelled.wait_for(|cancelled| *cancelled) => {
                    return Err(Error::GateClosed);
                }
                scan = lock => scan,
            }
        } else {
            lock.await
        };
        match self.read_usage_history_once(query, search.as_ref()).await {
            Err(Error::Conflict) => self.read_usage_history_once(query, search.as_ref()).await,
            result => result,
        }
    }

    async fn read_usage_history_once(
        &self,
        query: &UsageHistoryQuery,
        search: Option<&DisplaySearch<'_>>,
    ) -> Result<UsageHistoryReport, Error> {
        let filter = &query.filter;
        let bounds @ (from, to) = filter.validate()?;
        let after = query
            .after
            .as_ref()
            .map(|cursor| {
                if cursor.filter != *filter || cursor.position.id.len() > 128 {
                    return Err(Error::InvalidInput);
                }
                let position = &cursor.position;
                let time = position
                    .accepted_ms
                    .parse::<i64>()
                    .map_err(|_| Error::InvalidInput)?;
                if time.to_string() != position.accepted_ms {
                    return Err(Error::InvalidInput);
                }
                Ok((time, position.category.clone(), position.id.clone()))
            })
            .transpose()?;
        let mut seen_cursor = after.is_none();
        let mut totals = HistoryTotals::default();
        let mut groups = BTreeMap::<Attribution, HistoryTotals>::new();
        let mut page = BTreeMap::<(i64, String, String), HistoryRow>::new();
        let mut count = Count::default();
        let mut buckets = BTreeMap::<i128, HistoryBucket>::new();
        let companion_available = self
            .scan_usage_history(filter, bounds, search, |position, row, at| {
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
                if let Some(value) = value {
                    let bucket = i128::from(at - from) * GRAPH_BUCKETS / i128::from(to - from);
                    let bucket = buckets.entry(bucket).or_default();
                    bucket.latest = bucket.latest.max(at);
                    add(&mut bucket.known, value)?;
                    if matches!(row.total_source, Some("Reported" | "Statement")) {
                        add(&mut bucket.confirmed, value)?;
                    }
                }
                let rank = (at, position.category, position.id);
                seen_cursor |= after.as_ref() == Some(&rank);
                if after.as_ref().is_none_or(|cursor| rank > *cursor)
                    && (page.len() <= PAGE_SIZE
                        || page.last_key_value().is_some_and(|(last, _)| rank < *last))
                {
                    page.insert(rank, row);
                    if page.len() > PAGE_SIZE + 1 {
                        page.pop_last();
                    }
                }
                Ok(())
            })
            .await?;
        if !seen_cursor {
            return Err(Error::InvalidInput);
        }
        let next = if page.len() > PAGE_SIZE {
            page.pop_last();
            page.last_key_value()
                .map(|((at, category, id), _)| UsageHistoryCursor {
                    filter: filter.clone(),
                    position: Position {
                        accepted_ms: at.to_string(),
                        category: category.clone(),
                        id: id.clone(),
                    },
                })
        } else {
            None
        };
        let points = history_points(from, to, buckets)?;
        Ok(UsageHistoryReport {
            rows: page.into_values().collect(),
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
        let mut lines = Vec::new();
        let mut bytes = csv.len();
        self.scan_usage_history(filter, filter.validate()?, None, |position, row, at| {
            let line = row.csv(filter.world_id.as_deref().unwrap_or(""));
            bytes += line.len();
            if bytes > CSV_LIMIT {
                return Err(Error::InvalidInput);
            }
            lines.push(((at, position.category, position.id), line));
            Ok(())
        })
        .await?;
        lines.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        csv.reserve(bytes - csv.len());
        for (_, line) in lines {
            csv.push_str(&line);
        }
        Ok(csv.into_bytes())
    }
}

async fn usage_history_world(
    conn: &mut SqliteConnection,
    filter: &UsageHistoryFilter,
) -> Result<bool, Error> {
    // World-independent connection-test records have no world to retire;
    // they remain readable even when no world is registered.
    let Some(world) = filter.world_id.as_deref() else {
        if filter.kind == Some(UsageKind::Companion) {
            return Err(Error::InvalidInput);
        }
        return Ok(true);
    };
    let live = sqlx::query_scalar::<_, bool>(
        "SELECT r.id IS NULL FROM worlds w LEFT JOIN retired_worlds r ON r.id=w.id
         WHERE w.id=?1 AND (r.id IS NULL OR
           EXISTS(SELECT 1 FROM resource_executions e WHERE e.world_id=w.id) OR
           EXISTS(SELECT 1 FROM resource_metadata_context c WHERE c.world_id=w.id) OR
           EXISTS(SELECT 1 FROM resource_model_list_claims m WHERE m.world_id=w.id))",
    )
    .bind(world)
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
