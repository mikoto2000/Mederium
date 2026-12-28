//! Generation-only connection settings and body-free timing observations.
use super::*;
use std::time::Duration;

pub(crate) const DEFAULT_GENERATION_TIMEOUT_SECONDS: u16 = 500;
pub(crate) const GENERATION_TIMEOUT_RANGE: std::ops::RangeInclusive<u16> = 120..=600;

impl ResourceLedger {
    pub(crate) async fn set_generation_timeout(
        &self,
        connection: &str,
        revision: i64,
        expected_seconds: u16,
        seconds: u16,
    ) -> Result<(), Error> {
        uuid(connection)?;
        if !GENERATION_TIMEOUT_RANGE.contains(&seconds) {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::set_generation_timeout_in(
            &mut tx,
            connection,
            revision,
            Some(expected_seconds),
            seconds,
        )
        .await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn set_generation_timeout_in(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        connection: &str,
        revision: i64,
        expected_seconds: Option<u16>,
        seconds: u16,
    ) -> Result<(), Error> {
        let current: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
                .bind(connection)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        if current != Some(revision) {
            return Err(Error::Conflict);
        }
        let current: Option<u16> = sqlx::query_scalar(
            "SELECT seconds FROM resource_generation_timeouts WHERE connection_id=?",
        )
        .bind(connection)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let current = current.unwrap_or(DEFAULT_GENERATION_TIMEOUT_SECONDS);
        if current == seconds {
            return Ok(());
        }
        if expected_seconds.is_some_and(|expected| expected != current) {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO resource_generation_timeouts VALUES(?,?) ON CONFLICT(connection_id) DO UPDATE SET seconds=excluded.seconds")
            .bind(connection).bind(seconds).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }

    pub(crate) async fn generation_timeout(
        &self,
        connection: &str,
        fallback: Duration,
    ) -> Result<Duration, Error> {
        let seconds: Option<u16> = sqlx::query_scalar(
            "SELECT seconds FROM resource_generation_timeouts WHERE connection_id=?",
        )
        .bind(connection)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        Ok(seconds.map_or(fallback, |seconds| Duration::from_secs(seconds.into())))
    }

    pub(crate) async fn record_generation_timeout(
        &self,
        claim: &ResourceDispatchClaim,
        total: Duration,
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        let ms = i64::try_from(total.as_millis()).map_err(|_| Error::Overflow)?;
        sqlx::query("INSERT INTO resource_generation_timings(execution_id,timeout_ms) VALUES(?,?)")
            .bind(claim.execution_id())
            .bind(ms)
            .execute(&self.pool)
            .await
            .map_err(storage)?;
        Ok(())
    }

    pub(crate) async fn record_generation_elapsed(
        &self,
        claim: &ResourceDispatchClaim,
        elapsed: Duration,
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        let ms = i64::try_from(elapsed.as_millis()).map_err(|_| Error::Overflow)?;
        sqlx::query("UPDATE resource_generation_timings SET elapsed_ms=? WHERE execution_id=? AND elapsed_ms IS NULL")
            .bind(ms).bind(claim.execution_id()).execute(&self.pool).await.map_err(storage)?;
        Ok(())
    }
}

#[tokio::test]
async fn connection_generation_timeout_supports_old_and_explicit_settings() {
    let store = crate::generation2::Generation2Store::memory()
        .await
        .unwrap();
    let ledger = store.resources();
    let connection = uuid::Uuid::new_v4().to_string();
    let other = uuid::Uuid::new_v4().to_string();
    for id in [&connection, &other] {
        store
            .save_connection(crate::catalog::ConnectionDto {
                id: id.clone(),
                name: "Fixture".into(),
                url: "https://example.invalid/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
    }
    let default = Duration::from_secs(500);
    assert_eq!(
        ledger
            .generation_timeout(&connection, default)
            .await
            .unwrap(),
        default
    );
    for invalid in [119, 601] {
        assert_eq!(
            ledger
                .set_generation_timeout(&connection, 1, 120, invalid)
                .await,
            Err(Error::InvalidInput)
        );
    }
    ledger
        .set_generation_timeout(&connection, 1, 500, 180)
        .await
        .unwrap();
    assert_eq!(
        ledger
            .set_generation_timeout(&connection, 1, 120, 600)
            .await,
        Err(Error::Conflict)
    );
    assert_eq!(
        ledger.generation_timeout(&other, default).await.unwrap(),
        default
    );
    assert_eq!(
        ledger
            .generation_timeout(&connection, default)
            .await
            .unwrap(),
        Duration::from_secs(180)
    );
    assert_eq!(
        store
            .catalog()
            .await
            .unwrap()
            .connections
            .iter()
            .find(|c| c.id == connection)
            .unwrap()
            .revision,
        1
    );
}
