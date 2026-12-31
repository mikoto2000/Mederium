//! Local reference observations; this module is never a source for budget admission.
use super::*;
use mederium_domain::resources::usage::period_reference;
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqliteRow, FromRow, Sqlite, Transaction};
use std::collections::BTreeMap;

const MAX_DELTA: i64 = 1_000_000_000_000;
const HISTORY_PAGE: i64 = 20;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum Account {
    World,
    Companion,
}
impl Account {
    fn name(self) -> &'static str {
        match self {
            Self::World => "World",
            Self::Companion => "Companion",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountQuery {
    pub world_id: String,
    pub account: Account,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scope {
    pub world_id: String,
    pub account: Account,
    pub period_id: String,
}
impl Scope {
    fn validate(&self) -> Result<(), Error> {
        WorldId::parse(&self.world_id)?;
        uuid(&self.period_id)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DetailQuery {
    pub scope: Scope,
    pub page: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    id: String,
    starts_ms: String,
    ends_ms: Option<String>,
    current: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Periods {
    world_name: Option<String>,
    retired: bool,
    periods: Vec<Period>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Change {
    Set {
        delta: String,
        #[serde(rename = "coverageConfirmed")]
        coverage_confirmed: bool,
        reason: String,
    },
    Cancel,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub scope: Scope,
    pub change: Change,
}
impl Draft {
    fn values(&self) -> Result<(Option<i64>, bool, &str), Error> {
        self.scope.validate()?;
        let Change::Set {
            delta,
            coverage_confirmed,
            reason,
        } = &self.change
        else {
            return Ok((None, false, ""));
        };
        if reason.len() > 1024 || reason.chars().any(char::is_control) {
            return Err(Error::InvalidInput);
        }
        let parsed = delta
            .parse::<i64>()
            .ok()
            .filter(|n| *n != 0 && (-MAX_DELTA..=MAX_DELTA).contains(n))
            .filter(|n| n.to_string() == *delta || format!("+{n}") == *delta && *n > 0)
            .ok_or(Error::InvalidInput)?;
        Ok((Some(parsed), *coverage_confirmed, reason))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Confirmation {
    pub operation_id: String,
    pub confirmation: String,
    pub draft: Draft,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
enum Status {
    None,
    Applied,
    NeedsReview,
    Resolved,
    Cancelled,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    confirmation: String,
    settled: String,
    before: String,
    after: String,
    status: Status,
    covered_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    settled: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    remaining: Option<Option<String>>,
    unknown: usize,
    known_unsettled: usize,
    reference: String,
    status: Status,
    latest_delta: Option<String>,
    can_cancel: bool,
    history: Vec<History>,
    has_more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    operation_id: String,
    previous_id: Option<String>,
    confirmed_ms: String,
    delta: Option<String>,
    reason: String,
    settled: String,
    reference_at_confirmation: String,
    covered_count: usize,
    coverage_confirmed: bool,
}

#[derive(Serialize)]
struct PeriodState {
    settled: i64,
    held: i64,
    capacity: Option<i64>,
    version: i64,
    current: bool,
    retired: bool,
}

impl FromRow<'_, SqliteRow> for PeriodState {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            settled: row.try_get("settled")?,
            held: row.try_get("held")?,
            capacity: row.try_get("capacity")?,
            version: row.try_get("version")?,
            current: row.try_get("current")?,
            retired: row.try_get("retired")?,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct Member {
    id: String,
    usage: Option<i64>,
    usage_revision: i64,
    settlement_revision: Option<i64>,
    accounted: i64,
    measured: bool,
    unsent: bool,
}

impl FromRow<'_, SqliteRow> for Member {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            usage: row.try_get("usage")?,
            usage_revision: row.try_get("usage_revision")?,
            settlement_revision: row.try_get("settlement_revision")?,
            accounted: row.try_get("accounted")?,
            measured: row.try_get("measured")?,
            unsent: row.try_get("unsent")?,
        })
    }
}
impl Member {
    fn unsettled(&self) -> bool {
        !self.unsent
            && self.usage.is_some()
            && self.settlement_revision != Some(self.usage_revision)
    }

    fn evidenced(&self) -> bool {
        self.unsent || (self.measured && self.usage.is_some() && !self.unsettled())
    }
}

struct Record {
    operation_id: String,
    delta: Option<i64>,
    covered_target: Option<i64>,
    basis: String,
}
impl FromRow<'_, SqliteRow> for Record {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            operation_id: row.try_get("operation_id")?,
            delta: row.try_get("delta")?,
            covered_target: row.try_get("covered_target")?,
            basis: row.try_get("basis")?,
        })
    }
}

fn project_history(row: SqliteRow) -> Result<History, sqlx::Error> {
    Ok(History {
        operation_id: row.try_get("operation_id")?,
        previous_id: row.try_get("previous_id")?,
        confirmed_ms: row.try_get::<i64, _>("confirmed_ms")?.to_string(),
        delta: row
            .try_get::<Option<i64>, _>("delta")?
            .map(|n| n.to_string()),
        reason: row.try_get("reason")?,
        settled: row.try_get::<i64, _>("settled")?.to_string(),
        reference_at_confirmation: row.try_get::<i64, _>("preview_reference")?.to_string(),
        covered_count: row.try_get::<u32, _>("covered_count")? as usize,
        coverage_confirmed: row.try_get("coverage_confirmed")?,
    })
}

fn reconcile(
    settled: i64,
    members: &[Member],
    record: Option<&Record>,
) -> Result<(i64, Status), Error> {
    let Some(record) = record else {
        return Ok((settled, Status::None));
    };
    if record.delta.is_none() {
        return Ok((settled, Status::Cancelled));
    }
    let Some(target) = record.covered_target else {
        return Ok((settled, Status::NeedsReview));
    };
    let basis: Vec<Member> = serde_json::from_str(&record.basis).map_err(|_| Error::Storage)?;
    let current: BTreeMap<_, _> = members.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut covered = 0_i64;
    let mut was_unresolved = false;
    let mut now_unresolved = false;
    for old in &basis {
        let Some(new) = current.get(old.id.as_str()) else {
            return Ok((settled, Status::NeedsReview));
        };
        if new.usage_revision < old.usage_revision
            || new.settlement_revision < old.settlement_revision
            || (old.evidenced() && (!new.evidenced() || old.usage != new.usage))
        {
            return Ok((settled, Status::NeedsReview));
        }
        was_unresolved |= !old.evidenced();
        now_unresolved |= !new.evidenced();
        covered = covered.checked_add(new.accounted).ok_or(Error::Storage)?;
    }
    if was_unresolved && !now_unresolved {
        return Ok((settled, Status::Resolved));
    }
    Ok(match period_reference(settled, covered, target) {
        Ok(value) => (value, Status::Applied),
        Err(_) => (settled, Status::NeedsReview),
    })
}

const WORLD_PERIODS: &str = "
    SELECT p.id,p.starts_ms,COALESCE(c.closed_ms,p.ends_ms) AS ends_ms,p.id IS s.current_period AS current
    FROM world_token_periods p LEFT JOIN world_token_settings s ON s.world_id=p.world_id
    LEFT JOIN resource_period_closures c ON c.period_id=p.id AND c.world_id=p.world_id
    WHERE p.world_id=? ORDER BY current DESC,p.starts_ms DESC,p.rowid DESC";
const COMPANION_PERIODS: &str = "
    SELECT p.id,p.starts_ms,(
        SELECT q.starts_ms FROM companion_periods q
        WHERE q.world_id=p.world_id AND q.rowid>p.rowid
        ORDER BY q.rowid LIMIT 1
    ) AS ends_ms,NOT p.closed AS current
    FROM companion_periods p WHERE p.world_id=?
    ORDER BY current DESC,p.starts_ms DESC,p.rowid DESC";

const WORLD_STATE: &str = "
    SELECT p.consumed AS settled,p.held,p.capacity,p.revision AS version,
           p.id IS s.current_period AS current,r.id IS NOT NULL AS retired
    FROM world_token_periods p LEFT JOIN world_token_settings s ON s.world_id=p.world_id
    LEFT JOIN retired_worlds r ON r.id=p.world_id WHERE p.world_id=? AND p.id=?";
const COMPANION_STATE: &str = "
    SELECT p.consumed AS settled,p.held,p.capacity,0 AS version,
           NOT p.closed AS current,r.id IS NOT NULL AS retired
    FROM companion_periods p LEFT JOIN retired_worlds r ON r.id=p.world_id
    WHERE p.world_id=? AND p.id=?";

const WORLD_MEMBERS: &str = "
    SELECT e.id,u.total AS usage,COALESCE(u.revision,0) AS usage_revision,
           (SELECT max(v.usage_revision) FROM resource_account_versions v
            WHERE v.execution_id=e.id AND v.account='World') AS settlement_revision,
           COALESCE((SELECT v.target FROM resource_account_versions v
                     WHERE v.execution_id=e.id AND v.account='World'
                     ORDER BY v.usage_revision DESC LIMIT 1),0) AS accounted,
           COALESCE(u.evidence->>'$.input.source'='Reported'
                AND u.evidence->>'$.output.source'='Reported',0) AS measured,
           (n.execution_id IS NOT NULL OR c.status IS 'NotDispatched') AS unsent
    FROM resource_executions e
    JOIN resource_dispatch_claims d ON d.execution_id=e.id
    JOIN resource_required_accounts a ON a.execution_id=e.id AND a.account='World'
    LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
    LEFT JOIN resource_unsent_receipts n ON n.execution_id=e.id
    LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
    WHERE e.world_id=? AND e.period_id=? AND e.scope='World' ORDER BY e.id";
const COMPANION_MEMBERS: &str = "
    SELECT id,known AS usage,usage_revision,
           CASE WHEN settlement='Settled' AND known=accounted THEN usage_revision END AS settlement_revision,
           accounted,(reported IS NOT NULL OR usage_revision>0) AS measured,
           communication='NotDispatched' AS unsent
    FROM companion_executions WHERE world_id=? AND period_id=? ORDER BY id";
const HISTORY: &str = "
    SELECT operation_id,previous_id,confirmed_ms,delta,reason,settled,preview_reference,
           json_array_length(basis) AS covered_count,covered_target IS NOT NULL AS coverage_confirmed
    FROM period_usage_adjustments
    WHERE world_id=? AND account=? AND period_id=? ORDER BY sequence DESC LIMIT ? OFFSET ?";

async fn basis_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
) -> Result<(PeriodState, Vec<Member>), Error> {
    let (state_sql, members_sql) = match scope.account {
        Account::World => (WORLD_STATE, WORLD_MEMBERS),
        Account::Companion => (COMPANION_STATE, COMPANION_MEMBERS),
    };
    let state = sqlx::query_as(state_sql)
        .bind(&scope.world_id)
        .bind(&scope.period_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::InvalidInput)?;
    let members = sqlx::query_as(members_sql)
        .bind(&scope.world_id)
        .bind(&scope.period_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?;
    Ok((state, members))
}

async fn latest_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
) -> Result<Option<Record>, Error> {
    sqlx::query_as(
        "SELECT operation_id,delta,covered_target,basis FROM period_usage_adjustments
         WHERE world_id=? AND account=? AND period_id=? ORDER BY sequence DESC LIMIT 1",
    )
    .bind(&scope.world_id)
    .bind(scope.account.name())
    .bind(&scope.period_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)
}

async fn history_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
    limit: i64,
    offset: i64,
) -> Result<Vec<History>, Error> {
    sqlx::query(HISTORY)
        .bind(&scope.world_id)
        .bind(scope.account.name())
        .bind(&scope.period_id)
        .bind(limit)
        .bind(offset)
        .try_map(project_history)
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)
}

struct Prepared<'a> {
    preview: Preview,
    settled: i64,
    reference: i64,
    target: Option<i64>,
    delta: Option<i64>,
    reason: &'a str,
    previous_id: Option<String>,
    basis: Vec<Member>,
}

async fn prepare<'a>(
    tx: &mut Transaction<'_, Sqlite>,
    draft: &'a Draft,
) -> Result<Prepared<'a>, Error> {
    let (delta, coverage_confirmed, reason) = draft.values()?;
    let (state, mut members) = basis_in(tx, &draft.scope).await?;
    if state.retired {
        return Err(Error::Conflict);
    }
    let previous = latest_in(tx, &draft.scope).await?;
    if delta.is_none() && !previous.as_ref().is_some_and(|row| row.delta.is_some()) {
        return Err(Error::InvalidInput);
    }
    let (before, _) = reconcile(state.settled, &members, previous.as_ref())?;
    let proposed = state
        .settled
        .checked_add(delta.unwrap_or(0))
        .ok_or(Error::Overflow)?;
    if proposed < 0 {
        return Err(Error::InvalidInput);
    }

    let previous_id = previous.map(|row| row.operation_id);
    let confirmation_data =
        serde_json::to_vec(&(draft, &state, &members, &previous_id)).map_err(|_| Error::Storage)?;
    let confirmation = format!("{:x}", Sha256::digest(confirmation_data));
    members.retain(|member| !member.unsent);
    let covered = members.iter().try_fold(0_i64, |sum, m| {
        sum.checked_add(m.accounted).ok_or(Error::Storage)
    })?;
    let target = delta
        .filter(|_| coverage_confirmed && !members.is_empty() && covered <= state.settled)
        .and_then(|d| covered.checked_add(d))
        .filter(|target| *target >= 0);

    let (reference, status) = match (delta, target) {
        (None, _) => (state.settled, Status::Cancelled),
        (Some(_), None) => (state.settled, Status::NeedsReview),
        (Some(_), Some(_)) => (proposed, Status::Applied),
    };
    if target.is_none() {
        members.clear();
    }
    Ok(Prepared {
        preview: Preview {
            confirmation,
            settled: state.settled.to_string(),
            before: before.to_string(),
            after: reference.to_string(),
            status,
            covered_count: members.len(),
        },
        settled: state.settled,
        reference,
        target,
        delta,
        reason,
        previous_id,
        basis: members,
    })
}

impl ResourceLedger {
    pub async fn adjustment_periods(&self, query: &AccountQuery) -> Result<Periods, Error> {
        WorldId::parse(&query.world_id)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let (world_name, retired): (Option<String>, bool) = sqlx::query_as(
            "SELECT w.data->>'name',r.id IS NOT NULL FROM worlds w
             LEFT JOIN retired_worlds r ON r.id=w.id WHERE w.id=?",
        )
        .bind(&query.world_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(Error::InvalidInput)?;
        let periods_sql = match query.account {
            Account::World => WORLD_PERIODS,
            Account::Companion => COMPANION_PERIODS,
        };
        let periods = sqlx::query(periods_sql)
            .bind(&query.world_id)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?
            .into_iter()
            .map(|row| Period {
                id: row.get("id"),
                starts_ms: row.get::<i64, _>("starts_ms").to_string(),
                ends_ms: row
                    .get::<Option<i64>, _>("ends_ms")
                    .map(|ms| ms.to_string()),
                current: !retired && row.get::<bool, _>("current"),
            })
            .collect();
        tx.commit().await.map_err(storage)?;
        Ok(Periods {
            world_name,
            retired,
            periods,
        })
    }

    pub async fn adjustment_detail(&self, query: &DetailQuery) -> Result<Detail, Error> {
        let scope = &query.scope;
        scope.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let (state, members) = basis_in(&mut tx, scope).await?;
        let rows = history_in(
            &mut tx,
            scope,
            HISTORY_PAGE + 1,
            i64::from(query.page) * HISTORY_PAGE,
        )
        .await?;
        let latest = latest_in(&mut tx, scope).await?;
        let latest = latest.as_ref();
        let (reference, status) = reconcile(state.settled, &members, latest)?;
        let remaining = if state.current && !state.retired {
            Some(match scope.account {
                Account::World => state
                    .capacity
                    .map(|cap| (cap - state.settled).max(0).to_string()),
                Account::Companion => {
                    crate::observation_companion::account::budget_in(&mut tx, &scope.world_id)
                        .await?
                        .map(|budget| budget.available.to_string())
                }
            })
        } else {
            None
        };
        let detail = Detail {
            settled: state.settled.to_string(),
            remaining,
            unknown: members
                .iter()
                .filter(|m| !m.unsent && m.usage.is_none())
                .count(),
            known_unsettled: members.iter().filter(|m| m.unsettled()).count(),
            reference: reference.to_string(),
            status,
            latest_delta: latest.and_then(|row| row.delta).map(|n| n.to_string()),
            can_cancel: !state.retired && latest.is_some_and(|row| row.delta.is_some()),
            has_more: rows.len() > HISTORY_PAGE as usize,
            history: rows.into_iter().take(HISTORY_PAGE as usize).collect(),
        };
        tx.commit().await.map_err(storage)?;
        Ok(detail)
    }

    pub async fn preview_adjustment(&self, draft: &Draft) -> Result<Preview, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let prepared = prepare(&mut tx, draft).await?;
        tx.commit().await.map_err(storage)?;
        Ok(prepared.preview)
    }

    pub async fn confirm_adjustment(&self, input: &Confirmation) -> Result<History, Error> {
        uuid(&input.operation_id)?;
        if input.confirmation.len() != 64
            || !input
                .confirmation
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(Error::InvalidInput);
        }
        input.draft.values()?;
        let scope = &input.draft.scope;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let request = serde_json::to_string(&(&input.draft, &input.confirmation))
            .map_err(|_| Error::InvalidInput)?;
        let previous = sqlx::query(
            "SELECT operation_id,previous_id,confirmed_ms,delta,reason,settled,preview_reference,
                    json_array_length(basis) AS covered_count,covered_target IS NOT NULL AS coverage_confirmed,
                    confirmation FROM period_usage_adjustments WHERE operation_id=?",
        )
        .bind(&input.operation_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some(previous) = previous {
            if previous
                .try_get::<&str, _>("confirmation")
                .map_err(storage)?
                != request
            {
                return Err(Error::Conflict);
            }
            return project_history(previous).map_err(storage);
        }
        let prepared = prepare(&mut tx, &input.draft).await?;
        if input.confirmation != prepared.preview.confirmation {
            return Err(Error::StaleBudgetSnapshot);
        }
        let at = self.settlement_utc_ms().ok_or(Error::Storage)?;
        let basis = serde_json::to_string(&prepared.basis).map_err(|_| Error::Storage)?;
        let saved = sqlx::query(
            "INSERT INTO period_usage_adjustments(operation_id,world_id,account,period_id,previous_id,
                confirmed_ms,delta,reason,settled,preview_reference,covered_target,basis,confirmation)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)
             RETURNING operation_id,previous_id,confirmed_ms,delta,reason,settled,preview_reference,
                       json_array_length(basis) AS covered_count,covered_target IS NOT NULL AS coverage_confirmed",
        )
        .bind(&input.operation_id)
        .bind(&scope.world_id)
        .bind(scope.account.name())
        .bind(&scope.period_id)
        .bind(&prepared.previous_id)
        .bind(at)
        .bind(prepared.delta)
        .bind(prepared.reason)
        .bind(prepared.settled)
        .bind(prepared.reference)
        .bind(prepared.target)
        .bind(basis)
        .bind(request)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let receipt = project_history(saved).map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }

    pub async fn adjustment_csv(&self, scope: &Scope) -> Result<Vec<u8>, Error> {
        scope.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let (state, members) = basis_in(&mut tx, scope).await?;
        let rows = history_in(&mut tx, scope, -1, 0).await?;
        let latest = latest_in(&mut tx, scope).await?;
        let (reference, status) = reconcile(state.settled, &members, latest.as_ref())?;
        let mut csv = String::from(
            "\u{feff}world_id,account,period_id,operation_id,previous_id,confirmed_utc_ms,delta_tokens,reason,settled_at_confirmation,reference_at_confirmation,covered_count,coverage_confirmed,current_status,current_reference\r\n",
        );
        for (index, h) in rows.iter().enumerate() {
            let (state, current) = if index == 0 {
                (format!("{status:?}"), reference.to_string())
            } else {
                ("Superseded".into(), String::new())
            };
            use std::fmt::Write as _;
            writeln!(
                csv,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\r",
                scope.world_id,
                scope.account.name(),
                scope.period_id,
                h.operation_id,
                h.previous_id.as_deref().unwrap_or(""),
                h.confirmed_ms,
                h.delta.as_deref().unwrap_or(""),
                super::usage_report::csv_field(&h.reason),
                h.settled,
                h.reference_at_confirmation,
                h.covered_count,
                h.coverage_confirmed,
                state,
                current,
            )
            .map_err(|_| Error::Storage)?;
            if csv.len() > 32 * 1024 * 1024 {
                return Err(Error::InvalidInput);
            }
        }
        tx.commit().await.map_err(storage)?;
        Ok(csv.into_bytes())
    }
}

#[cfg(test)]
mod tests;
