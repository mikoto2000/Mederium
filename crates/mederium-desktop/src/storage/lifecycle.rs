//! Shared read-only stopped boundary, independent of financial accounts.
use mederium_domain::Error;
use sqlx::{Sqlite, Transaction};

pub(crate) async fn ensure_stopped_in(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
    let (lifecycle, intent): (String, bool) =
        sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(|_| Error::Storage)?;
    let unfinished: i64 =
        sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
            .fetch_one(&mut **tx)
            .await
            .map_err(|_| Error::Storage)?;
    if !matches!(lifecycle.as_str(), "Stopped" | "Paused") || intent || unfinished > 0 {
        return Err(Error::Conflict);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn g2_stopped_boundary_is_read_only_and_requires_no_intent_or_unfinished_turn() {
        let store = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        for unfinished in [false, true] {
            if unfinished {
                sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES('stopped-boundary-fixture',1,'{}','[]')")
                    .execute(&store.resources().pool).await.unwrap();
            }
            for lifecycle in [
                "Stopped", "Paused", "Running", "Pausing", "Stopping", "Dormant", "Error",
            ] {
                for intent in [false, true] {
                    sqlx::query("UPDATE checkpoint SET lifecycle=?,run_intent=? WHERE singleton=1")
                        .bind(lifecycle)
                        .bind(intent)
                        .execute(&store.resources().pool)
                        .await
                        .unwrap();
                    let mut tx = store.resources().pool.begin().await.unwrap();
                    let before: i64 = sqlx::query_scalar("SELECT total_changes()")
                        .fetch_one(&mut *tx)
                        .await
                        .unwrap();
                    let result = crate::storage::ensure_stopped_in(&mut tx).await;
                    let expected =
                        if matches!(lifecycle, "Stopped" | "Paused") && !intent && !unfinished {
                            Ok(())
                        } else {
                            Err(Error::Conflict)
                        };
                    assert_eq!(result, expected, "{lifecycle}/{intent}/{unfinished}");
                    let after: i64 = sqlx::query_scalar("SELECT total_changes()")
                        .fetch_one(&mut *tx)
                        .await
                        .unwrap();
                    assert_eq!(before, after);
                    tx.rollback().await.unwrap();
                }
            }
        }
        store.close().await;
    }
}
