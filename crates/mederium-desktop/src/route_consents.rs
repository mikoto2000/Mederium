//! Native-minted, short-lived reviews. IPC never accepts a route snapshot.
use crate::{
    route_policy::{AuthMode, PlaintextConsent, RouteApproval, RouteSnapshot},
    storage::SqliteStore,
};
use mederium_domain::{configuration::ConnectionId, Error};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
use std::{collections::BTreeMap, net::SocketAddr};
use tokio::sync::Mutex;

const REVIEW_TTL_MS: u64 = 120_000;
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn consent_name(consent: PlaintextConsent) -> &'static str {
    match consent {
        PlaintextConsent::Denied => "Denied",
        PlaintextConsent::BodyOnly => "BodyOnly",
        PlaintextConsent::DedicatedKeyAndBody => "DedicatedKeyAndBody",
    }
}
fn parse_consent(value: &str) -> Result<PlaintextConsent, Error> {
    match value {
        "Denied" => Ok(PlaintextConsent::Denied),
        "BodyOnly" => Ok(PlaintextConsent::BodyOnly),
        "DedicatedKeyAndBody" => Ok(PlaintextConsent::DedicatedKeyAndBody),
        _ => Err(Error::Storage),
    }
}
fn parse_auth(value: &str) -> Result<AuthMode, Error> {
    match value {
        "none" => Ok(AuthMode::None),
        "bearer" => Ok(AuthMode::Bearer),
        _ => Err(Error::GateClosed),
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteReviewDto {
    pub review_id: String,
    pub connection_id: String,
    pub connection_revision: i64,
    pub approval_revision: i64,
    pub url: String,
    pub addresses: Vec<String>,
    pub network: String,
    pub interface: Option<u32>,
    pub auth_mode: String,
    pub plaintext: bool,
    pub expires_in_ms: u64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteConsentReceipt {
    pub revision: i64,
    pub replayed: bool,
}
#[derive(Clone)]
struct PendingReview {
    connection_id: String,
    config_revision: i64,
    approval_revision: i64,
    auth: AuthMode,
    route: RouteSnapshot,
    issued_ms: u64,
}
#[derive(Default)]
pub struct RouteConsentService {
    pending: Mutex<BTreeMap<String, PendingReview>>,
}
// Deliberately private persistence format; validate through RouteSnapshot on
// load. Export/import must omit consent and observed local network identities.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteRecord {
    base: String,
    addresses: Vec<SocketAddr>,
    network: String,
    interface: Option<u32>,
}
impl RouteRecord {
    fn new(route: &RouteSnapshot) -> Self {
        Self {
            base: route.base_url().into(),
            addresses: route.addresses().to_vec(),
            network: route.network_identity().into(),
            interface: route.interface(),
        }
    }
    fn snapshot(self) -> Result<RouteSnapshot, Error> {
        RouteSnapshot::new(&self.base, &self.addresses, &self.network, self.interface)
            .map_err(|_| Error::Storage)
    }
}
async fn connection_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    revision: i64,
    route: &RouteSnapshot,
) -> Result<AuthMode, Error> {
    let row=sqlx::query("SELECT revision,json_extract(data,'$.url'),json_extract(data,'$.authMode') FROM connections WHERE id=?").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    if row.get::<i64, _>(0) != revision {
        return Err(Error::Conflict);
    }
    if row.get::<String, _>(1) != route.base_url() {
        return Err(Error::GateClosed);
    }
    parse_auth(&row.get::<String, _>(2))
}
async fn latest_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<i64, Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(max(revision),0) FROM connection_route_approvals WHERE connection_id=?",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}
async fn replay_in(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    review: &str,
    consent: PlaintextConsent,
) -> Result<Option<RouteConsentReceipt>, Error> {
    let row = sqlx::query(
        "SELECT review_id,plaintext,revision FROM route_approval_receipts WHERE command_id=?",
    )
    .bind(command)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    row.map(|row| {
        if row.get::<String, _>(0) != review || row.get::<String, _>(1) != consent_name(consent) {
            return Err(Error::Conflict);
        }
        Ok(RouteConsentReceipt {
            revision: row.get(2),
            replayed: true,
        })
    })
    .transpose()
}
impl RouteConsentService {
    pub fn new() -> Self {
        Self::default()
    }
    pub(crate) async fn pending_context(
        &self,
        review: &str,
    ) -> Result<(String, i64, RouteSnapshot), Error> {
        ConnectionId::parse(review)?;
        let pending = self.pending.lock().await;
        let frozen = pending.get(review).ok_or(Error::GateClosed)?;
        Ok((
            frozen.connection_id.clone(),
            frozen.config_revision,
            frozen.route.clone(),
        ))
    }
    pub(crate) async fn clear_pending(&self) {
        self.pending.lock().await.clear();
    }
    /// `route` comes from native observation; `now_ms` from the session's
    /// monotonic clock. Neither value is accepted from a WebView request.
    pub async fn review(
        &self,
        store: &SqliteStore,
        id: &str,
        revision: i64,
        route: &RouteSnapshot,
        now_ms: u64,
    ) -> Result<RouteReviewDto, Error> {
        ConnectionId::parse(id)?;
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = store.pool.begin().await.map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let auth = connection_in(&mut tx, id, revision, route).await?;
        let approval_revision = latest_in(&mut tx, id).await?;
        tx.commit().await.map_err(storage)?;
        let mut pending = self.pending.lock().await;
        pending.retain(|_, review| {
            review.connection_id != id
                && now_ms
                    .checked_sub(review.issued_ms)
                    .is_some_and(|age| age <= REVIEW_TTL_MS)
        });
        if pending.len() >= 32 {
            return Err(Error::GateClosed);
        }
        let review_id = uuid::Uuid::new_v4().to_string();
        pending.insert(
            review_id.clone(),
            PendingReview {
                connection_id: id.into(),
                config_revision: revision,
                approval_revision,
                auth,
                route: route.clone(),
                issued_ms: now_ms,
            },
        );
        Ok(RouteReviewDto {
            review_id,
            connection_id: id.into(),
            connection_revision: revision,
            approval_revision,
            url: route.base_url().into(),
            addresses: route.addresses().iter().map(ToString::to_string).collect(),
            network: route.network_identity().into(),
            interface: route.interface(),
            auth_mode: match auth {
                AuthMode::None => "none",
                AuthMode::Bearer => "bearer",
            }
            .into(),
            plaintext: route.base_url().starts_with("http:"),
            expires_in_ms: REVIEW_TTL_MS,
        })
    }
    /// Caller reobserves the full route immediately before confirming. A saved
    /// command receipt is metadata only and never reactivates an old approval.
    pub async fn approve_generation2(
        &self,
        store: &crate::generation2::Generation2Store,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
        observed: &RouteSnapshot,
        now_ms: u64,
    ) -> Result<RouteConsentReceipt, Error> {
        self.approve_target(
            store.native_catalog(),
            command,
            review,
            consent,
            observed,
            now_ms,
        )
        .await
    }
    async fn approve_target(
        &self,
        store: &SqliteStore,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
        observed: &RouteSnapshot,
        now_ms: u64,
    ) -> Result<RouteConsentReceipt, Error> {
        ConnectionId::parse(command)?;
        ConnectionId::parse(review)?;
        let mut tx = store
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some(receipt) = replay_in(&mut tx, command, review, consent).await? {
            tx.commit().await.map_err(storage)?;
            return Ok(receipt);
        }
        let mut pending = self.pending.lock().await;
        let frozen = pending.get(review).ok_or(Error::GateClosed)?;
        let age = now_ms
            .checked_sub(frozen.issued_ms)
            .ok_or(Error::GateClosed)?;
        if age > REVIEW_TTL_MS {
            return Err(Error::RouteReviewExpired);
        }
        if &frozen.route != observed {
            return Err(Error::ConnectionRouteChanged);
        }
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let unfinished: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM resource_executions e WHERE NOT EXISTS(SELECT 1 FROM resource_communication_facts c WHERE c.execution_id=e.id) AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts u WHERE u.execution_id=e.id)) + (SELECT count(*) FROM resource_metadata_claims c WHERE NOT EXISTS(SELECT 1 FROM resource_metadata_completions f WHERE f.count_id=c.count_id))").fetch_one(&mut *tx).await.map_err(storage)?;
        if unfinished != 0 {
            return Err(Error::Conflict);
        }
        let auth = connection_in(
            &mut tx,
            &frozen.connection_id,
            frozen.config_revision,
            observed,
        )
        .await?;
        if auth != frozen.auth
            || latest_in(&mut tx, &frozen.connection_id).await? != frozen.approval_revision
        {
            return Err(Error::Conflict);
        }
        let revision = frozen
            .approval_revision
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        RouteApproval::approve(observed.clone(), auth, consent, revision).map_err(|error| {
            match error {
                Error::GateClosed => Error::ConnectionRouteBlocked,
                other => other,
            }
        })?;
        let encoded =
            serde_json::to_string(&RouteRecord::new(observed)).map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO connection_route_approvals VALUES(?,?,?,?,?)")
            .bind(&frozen.connection_id)
            .bind(revision)
            .bind(frozen.config_revision)
            .bind(encoded)
            .bind(consent_name(consent))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO route_approval_receipts VALUES(?,?,?,?,?)")
            .bind(command)
            .bind(review)
            .bind(&frozen.connection_id)
            .bind(revision)
            .bind(consent_name(consent))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        pending.remove(review);
        Ok(RouteConsentReceipt {
            revision,
            replayed: false,
        })
    }
}
impl SqliteStore {
    pub(crate) async fn route_consent_replay(
        &self,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
    ) -> Result<Option<RouteConsentReceipt>, Error> {
        ConnectionId::parse(command)?;
        ConnectionId::parse(review)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let receipt = replay_in(&mut tx, command, review, consent).await?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
    /// No client supplied approval object. Always require the latest persisted
    /// consent, current connection revision and freshly observed route.
    pub async fn connection_route_approval(
        &self,
        id: &str,
        config_revision: i64,
        consent_revision: i64,
        observed: &RouteSnapshot,
    ) -> Result<RouteApproval, Error> {
        ConnectionId::parse(id)?;
        if config_revision <= 0 || consent_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let approval = Self::connection_route_approval_in(
            &mut tx,
            id,
            config_revision,
            consent_revision,
            observed,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(approval)
    }
    pub(crate) async fn connection_route_approval_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        config_revision: i64,
        consent_revision: i64,
        observed: &RouteSnapshot,
    ) -> Result<RouteApproval, Error> {
        let auth = connection_in(tx, id, config_revision, observed).await?;
        let row=sqlx::query("SELECT revision,config_revision,route_json,plaintext FROM connection_route_approvals WHERE connection_id=? ORDER BY revision DESC LIMIT 1").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        if row.get::<i64, _>(0) != consent_revision || row.get::<i64, _>(1) != config_revision {
            return Err(Error::GateClosed);
        }
        let record: RouteRecord =
            serde_json::from_str(&row.get::<String, _>(2)).map_err(|_| Error::Storage)?;
        let approval = RouteApproval::approve(
            record.snapshot()?,
            auth,
            parse_consent(&row.get::<String, _>(3))?,
            consent_revision,
        )?;
        approval.revalidate(observed, auth, consent_revision)?;
        Ok(approval)
    }
    /// Native persisted seed only. The gateway must still reobserve before HTTP.
    pub(crate) async fn approved_route_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        config_revision: i64,
    ) -> Result<RouteSnapshot, Error> {
        Self::approved_route_with_revision_in(tx, id, config_revision)
            .await
            .map(|(route, _)| route)
    }

    pub(crate) async fn approved_route_with_revision_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        config_revision: i64,
    ) -> Result<(RouteSnapshot, i64), Error> {
        let row = sqlx::query("SELECT revision,route_json FROM connection_route_approvals WHERE connection_id=? ORDER BY revision DESC LIMIT 1")
            .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        let record: RouteRecord =
            serde_json::from_str(&row.get::<String, _>(1)).map_err(|_| Error::Storage)?;
        let route = record.snapshot()?;
        let revision = row.get(0);
        Self::connection_route_approval_in(tx, id, config_revision, revision, &route).await?;
        Ok((route, revision))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ConnectionDto;
    async fn fixture() -> (
        crate::generation2::Generation2Store,
        String,
        RouteSnapshot,
        RouteConsentService,
    ) {
        let store = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(ConnectionDto {
                id: id.clone(),
                name: "fixture".into(),
                url: "http://localhost:8888/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            "http://localhost:8888/v1",
            &["127.0.0.1:8888".parse().unwrap()],
            "loopback",
            Some(1),
        )
        .unwrap();
        (store, id, route, RouteConsentService::new())
    }
    #[tokio::test]
    async fn model_discovery_projection_tracks_current_approval_without_writes() {
        let (store, id, route, service) = fixture().await;
        let initial = store.player_snapshot().await.unwrap();
        assert!(initial.catalog.profiles.is_empty());
        assert_eq!(
            serde_json::to_value(&initial.connection_discovery).unwrap(),
            serde_json::json!([{
                "connectionId": id,
                "connectionRevision": 1,
                "approvalRevision": null,
            }]),
        );
        for approval_revision in [1, 2] {
            let review = service
                .review(store.native_catalog(), &id, 1, &route, 0)
                .await
                .unwrap();
            service
                .approve_generation2(
                    &store,
                    &uuid::Uuid::new_v4().to_string(),
                    &review.review_id,
                    PlaintextConsent::BodyOnly,
                    &route,
                    1,
                )
                .await
                .unwrap();
            let current = store.player_snapshot().await.unwrap();
            assert_eq!(
                serde_json::to_value(&current.connection_discovery).unwrap(),
                serde_json::json!([{
                    "connectionId": id,
                    "connectionRevision": 1,
                    "approvalRevision": approval_revision,
                }]),
            );
        }
        let mut connection = initial.catalog.connections.into_iter().next().unwrap();
        connection.url = "http://localhost:8889/v1".into();
        store.save_connection(connection).await.unwrap();
        let changed = store.player_snapshot().await.unwrap();
        assert_eq!(
            serde_json::to_value(&changed.connection_discovery).unwrap(),
            serde_json::json!([{
                "connectionId": id,
                "connectionRevision": 2,
                "approvalRevision": null,
            }]),
        );
        for query in [
            "SELECT count(*) FROM resource_model_list_claims",
            "SELECT count(*) FROM resource_executions",
            "SELECT count(*) FROM resource_probe_holds",
            "SELECT count(*) FROM resource_token_model_versions",
        ] {
            let count: i64 = sqlx::query_scalar(query)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
            assert_eq!(count, 0, "{query}");
        }
        let approved: i64 = sqlx::query_scalar("SELECT count(*) FROM connection_route_approvals")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(approved, 2);
    }

    #[tokio::test]
    async fn failed_receipt_rolls_back_approval_and_keeps_review_for_explicit_new_command() {
        let (store, id, route, service) = fixture().await;
        let review = service
            .review(store.native_catalog(), &id, 1, &route, 0)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_route_receipt BEFORE INSERT ON route_approval_receipts BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.resources().pool).await.unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        assert!(matches!(
            service
                .approve_generation2(
                    &store,
                    &command,
                    &review.review_id,
                    PlaintextConsent::BodyOnly,
                    &route,
                    1
                )
                .await,
            Err(Error::Storage)
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM connection_route_approvals")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        sqlx::raw_sql("DROP TRIGGER fail_route_receipt")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let receipt = service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                2,
            )
            .await
            .unwrap();
        assert_eq!(receipt.revision, 1);
    }
    #[tokio::test]
    async fn active_world_or_unfinished_send_intent_cannot_change_consent() {
        let (store, id, route, service) = fixture().await;
        let review = service
            .review(store.native_catalog(), &id, 1, &route, 0)
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            service
                .approve_generation2(
                    &store,
                    &uuid::Uuid::new_v4().to_string(),
                    &review.review_id,
                    PlaintextConsent::BodyOnly,
                    &route,
                    1
                )
                .await,
            Err(Error::Conflict)
        ));
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let pending = crate::test_support::pending_probe(&store, &id).await;
        assert!(matches!(
            service
                .approve_generation2(
                    &store,
                    &uuid::Uuid::new_v4().to_string(),
                    &review.review_id,
                    PlaintextConsent::BodyOnly,
                    &route,
                    2
                )
                .await,
            Err(Error::Conflict)
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM connection_route_approvals")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        pending.interrupt(&store).await;
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                3,
            )
            .await
            .unwrap();
        let held: i64 =
            sqlx::query_scalar("SELECT held FROM resource_probe_holds WHERE execution_id=?")
                .bind(pending.execution_id())
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        assert_eq!(held, 53);
    }
}

#[cfg(test)]
#[path = "../tests/support/route_consents_contracts.rs"]
mod product_contracts;
