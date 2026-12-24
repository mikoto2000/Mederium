//! Read-only history of World account changes in the selected budget window.
use super::*;
use sqlx::{sqlite::SqliteRow, Sqlite, Transaction};

const INTERVALS: usize = 120;
const BATCH_SIZE: i64 = 8192;

pub(crate) async fn selected_world_tokens_in(
    tx: &mut Transaction<'_, Sqlite>,
) -> Result<Option<SqliteRow>, Error> {
    sqlx::query("SELECT s.world_id,s.mode,s.capacity,s.revision,s.current_period,s.cycle,s.timezone,s.alert_enabled,s.alert_threshold,s.alert_revision,p.consumed,p.revision AS period_revision,p.starts_ms,p.ends_ms,p.cycle AS effective_cycle,p.timezone AS effective_timezone FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id JOIN worlds w ON w.id=s.world_id WHERE w.singleton=1")
        .fetch_optional(&mut **tx).await.map_err(storage)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldUsageChartQuery {
    pub world_id: String,
    pub period_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldUsageChart {
    pub world_id: String,
    pub period_id: String,
    pub revision: i64,
    pub limit: Option<String>,
    pub consumed: String,
    pub pending: bool,
    pub series: Option<WorldUsageSeries>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldUsageSeries {
    pub interval_ms: Option<i64>,
    pub points: Vec<WorldUsagePoint>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldUsagePoint {
    pub at_ms: i64,
    pub consumed: String,
}

impl ResourceLedger {
    pub async fn world_usage_chart(
        &self,
        world: &str,
        period: &str,
    ) -> Result<WorldUsageChart, Error> {
        WorldId::parse(world)?;
        uuid(period)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let row = selected_world_tokens_in(&mut tx)
            .await?
            .ok_or(Error::StaleBudgetSnapshot)?;
        if row.get::<&str, _>("world_id") != world || row.get::<&str, _>("current_period") != period
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let starts = row.get("starts_ms");
        let consumed: i64 = row.get("consumed");
        let series = match self.settlement_utc_ms() {
            Some(now) if (0..=now).contains(&starts) => read_series(
                &mut tx,
                period,
                starts,
                now,
                row.get("period_revision"),
                consumed,
            )
            .await
            .ok(),
            _ => None,
        };
        let pending = world_usage_pending_in(&mut tx, world, period).await?;
        tx.commit().await.map_err(storage)?;
        Ok(WorldUsageChart {
            world_id: world.into(),
            period_id: period.into(),
            revision: row.get("revision"),
            limit: row.get::<Option<i64>, _>("capacity").map(|n| n.to_string()),
            consumed: consumed.to_string(),
            pending,
            series,
        })
    }
}

async fn world_usage_pending_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    period: &str,
) -> Result<bool, Error> {
    sqlx::query_scalar(WORLD_USAGE_PENDING)
        .bind(world)
        .bind(period)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)
}

// Check the indexed account receipts first so a settled execution needs no
// claim, transport, or identity read. Receipt tables hold the applied revision.
const WORLD_USAGE_PENDING: &str = "SELECT EXISTS(
        SELECT 1 FROM resource_executions e
        WHERE e.world_id=? AND e.period_id=? AND e.scope='World'
          AND CASE
                WHEN EXISTS(SELECT 1 FROM resource_usage_revisions u WHERE u.execution_id=e.id)
                THEN NOT EXISTS(SELECT 1 FROM resource_account_adjustments r
                    WHERE r.execution_id=e.id AND r.account='World'
                      AND r.usage_revision=(SELECT max(u.revision) FROM resource_usage_revisions u
                                          WHERE u.execution_id=e.id))
                ELSE NOT EXISTS(SELECT 1 FROM resource_account_receipts r
                                WHERE r.execution_id=e.id AND r.account='World')
              END
          AND EXISTS(SELECT 1 FROM resource_dispatch_claims c WHERE c.execution_id=e.id)
          AND EXISTS(SELECT 1 FROM resource_required_accounts a
                     WHERE a.execution_id=e.id AND a.account='World')
          AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
          AND NOT EXISTS(SELECT 1 FROM resource_transport_failures f
                         WHERE f.execution_id=e.id AND f.evidence='NotDispatched')
          AND COALESCE(json_extract(e.identity,'$.countTowardsWorldBudget'),1)=1
    )";

// Keyset batches keep memory bounded. SQLite encodes only the three index
// fields needed here, avoiding one async crossing per receipt.
const SETTLEMENT_BATCH: &str =
    "SELECT json_group_array(json_array(period_revision,settled_ms,delta)) FROM (
        SELECT period_revision,settled_ms,delta FROM resource_world_settlement_times
        WHERE period_id=? AND period_revision>? AND delta<>0
        ORDER BY period_revision LIMIT ?
    )";

async fn read_series(
    tx: &mut Transaction<'_, Sqlite>,
    period: &str,
    starts: i64,
    now: i64,
    period_revision: i64,
    consumed: i64,
) -> Result<WorldUsageSeries, Error> {
    let mut series = Series::new(starts, now);
    let mut revision = 1;
    loop {
        let batch: String = sqlx::query_scalar(SETTLEMENT_BATCH)
            .bind(period)
            .bind(revision)
            .bind(BATCH_SIZE)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        let rows: Vec<(i64, Option<i64>, i64)> =
            serde_json::from_str(&batch).map_err(|_| Error::Storage)?;
        let count = rows.len() as i64;
        for (next, time, delta) in rows {
            if next <= revision || next > period_revision {
                return Err(Error::Storage);
            }
            revision = next;
            series.apply(time.ok_or(Error::Storage)?, delta)?;
        }
        if count < BATCH_SIZE {
            break;
        }
    }
    series.finish(consumed)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Point {
    at_ms: i64,
    consumed: i128,
}

struct Bucket {
    first: Point,
    min: Point,
    max: Point,
    last: Point,
}

impl Bucket {
    fn add(&mut self, point: Point) {
        self.last = point;
        if point.consumed < self.min.consumed {
            self.min = point;
        }
        if point.consumed > self.max.consumed {
            self.max = point;
        }
    }

    fn points(self) -> [Point; 4] {
        let mut points = [self.first, self.min, self.max, self.last];
        points.sort_by_key(|p| p.at_ms);
        points
    }
}

struct Series {
    starts: i64,
    now: i64,
    width: i64,
    consumed: i128,
    last: Option<Point>,
    exact: Option<Vec<Point>>,
    buckets: [Option<Bucket>; INTERVALS],
}

impl Series {
    fn new(starts: i64, now: i64) -> Self {
        let seconds = (now - starts + 999) / 1000;
        let width = ((seconds + INTERVALS as i64 - 1) / INTERVALS as i64).max(1) * 1000;
        Self {
            starts,
            now,
            width,
            consumed: 0,
            last: None,
            exact: Some(Vec::new()),
            buckets: std::array::from_fn(|_| None),
        }
    }

    fn apply(&mut self, at_ms: i64, delta: i64) -> Result<(), Error> {
        if at_ms < self.starts || at_ms > self.now || self.last.is_some_and(|p| at_ms < p.at_ms) {
            return Err(Error::Storage);
        }
        let consumed = self
            .consumed
            .checked_add(i128::from(delta))
            .ok_or(Error::Overflow)?;
        if consumed < 0 || consumed > i128::from(i64::MAX) {
            return Err(Error::Storage);
        }
        self.consumed = consumed;
        let point = Point { at_ms, consumed };
        if let Some(previous) = self.last.replace(point).filter(|p| p.at_ms != at_ms) {
            self.record(previous);
        }
        Ok(())
    }

    fn record(&mut self, point: Point) {
        if let Some(exact) = &mut self.exact {
            exact.push(point);
            if exact.len() > INTERVALS {
                self.exact = None;
            }
        }
        let index = (((point.at_ms - self.starts) / self.width) as usize).min(INTERVALS - 1);
        match &mut self.buckets[index] {
            Some(bucket) => bucket.add(point),
            bucket => {
                *bucket = Some(Bucket {
                    first: point,
                    min: point,
                    max: point,
                    last: point,
                })
            }
        }
    }

    fn finish(mut self, consumed: i64) -> Result<WorldUsageSeries, Error> {
        if self.consumed != i128::from(consumed) {
            return Err(Error::Storage);
        }
        if let Some(last) = self.last {
            self.record(last);
        }
        let mut points = vec![Point {
            at_ms: self.starts,
            consumed: 0,
        }];
        let interval_ms = match self.exact {
            Some(exact) => {
                points.extend(exact);
                None
            }
            None => {
                points.extend(self.buckets.into_iter().flatten().flat_map(Bucket::points));
                Some(self.width)
            }
        };
        points.push(Point {
            at_ms: self.now,
            consumed: self.consumed,
        });
        points.dedup();
        Ok(WorldUsageSeries {
            interval_ms,
            points: points
                .into_iter()
                .map(|p| WorldUsagePoint {
                    at_ms: p.at_ms,
                    consumed: p.consumed.to_string(),
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests;
