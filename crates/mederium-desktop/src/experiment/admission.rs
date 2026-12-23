//! External, finite dispatch accounting kept outside all G2 checkpoints.
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqliteConnectOptions, Row, Sqlite, SqlitePool, Transaction};
use std::{io, path::Path};
use uuid::Uuid;

pub(crate) mod allocation;
mod dispatch;
pub(crate) mod evidence;
pub(crate) mod lifecycle;
mod managed;
mod pricing;
pub(crate) mod reconciliation;
use pricing::Cost;
pub(crate) use pricing::Pricing;
mod resources;
pub(crate) use dispatch::{utc_ms, DispatchBudget, DispatchReservation};
pub(crate) use resources::Lease;
pub(crate) use resources::ResourceCondition;
#[cfg(test)]
pub(crate) use resources::{Allocation, Observation};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    Unapproved,
    Expired,
    Unresolved,
    Limit,
    Duplicate,
    MissingEvidence,
    ResourceUnavailable,
    Storage,
}

impl From<sqlx::Error> for Refusal {
    fn from(_: sqlx::Error) -> Self {
        Self::Storage
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Amount {
    pub cost: i64,
    pub tokens: i64,
    pub requests: i64,
}

impl Amount {
    fn finite(self) -> bool {
        self.cost >= 0 && self.tokens >= 0 && self.requests > 0
    }

    fn fits(self, limit: Self) -> bool {
        self.cost <= limit.cost && self.tokens <= limit.tokens && self.requests <= limit.requests
    }

    fn remaining(self, used: Self) -> Result<Self, Refusal> {
        if !used.fits(self) {
            return Err(Refusal::Limit);
        }
        Ok(Self {
            cost: self.cost - used.cost,
            tokens: self.tokens - used.tokens,
            requests: self.requests - used.requests,
        })
    }

    fn add(self, other: Self) -> Result<Self, Refusal> {
        Ok(Self {
            cost: self.cost.checked_add(other.cost).ok_or(Refusal::Storage)?,
            tokens: self
                .tokens
                .checked_add(other.tokens)
                .ok_or(Refusal::Storage)?,
            requests: self
                .requests
                .checked_add(other.requests)
                .ok_or(Refusal::Storage)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TransportClass {
    #[default]
    Fake,
    Https,
}
impl TransportClass {
    fn is_fake(&self) -> bool {
        *self == Self::Fake
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Grant {
    pub id: Uuid,
    pub version: u32,
    pub experiment: Uuid,
    pub trial: Uuid,
    pub phase: u32,
    pub route: String,
    pub model: String,
    pub connection_id: Uuid,
    pub profile_id: Uuid,
    pub connection_revision: i64,
    pub route_revision: i64,
    pub profile_revision: i64,
    pub contract_revision: i64,
    pub credential_revision: Option<i64>,
    pub purposes: Vec<String>,
    pub data: Vec<String>,
    pub not_before_ms: i64,
    pub expires_ms: i64,
    pub experiment_limit: Amount,
    pub trial_limit: Amount,
    pub max_wire_bytes: usize,
    pub max_output_tokens: u32,
    pub ceiling: Amount,
    pub resource: ResourceCondition,
    #[serde(default, skip_serializing_if = "TransportClass::is_fake")]
    pub transport: TransportClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing: Option<Pricing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configuration_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_api: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_public_key: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Claim {
    pub approval: Uuid,
    pub approval_version: u32,
    pub experiment: Uuid,
    pub trial: Uuid,
    pub phase: u32,
    pub execution: Uuid,
    pub route: String,
    pub model: String,
    pub connection_id: Uuid,
    pub profile_id: Uuid,
    pub connection_revision: i64,
    pub route_revision: i64,
    pub profile_revision: i64,
    pub contract_revision: i64,
    pub credential_revision: Option<i64>,
    pub purpose: String,
    pub data: Vec<String>,
    pub wire_bytes: usize,
    pub output_tokens: u32,
    pub wire_digest: String,
    #[serde(default, skip_serializing_if = "TransportClass::is_fake")]
    pub transport: TransportClass,
}

fn valid_scopes(items: &[String]) -> bool {
    (1..=32).contains(&items.len())
        && items.iter().all(|item| {
            (1..=48).contains(&item.len())
                && item
                    .bytes()
                    .all(|byte| byte.is_ascii_alphabetic() || byte == b':')
        })
}

impl Grant {
    fn validate(&self) -> Result<(), Refusal> {
        let route = url::Url::parse(&self.route).map_err(|_| Refusal::Unapproved)?;
        if route.scheme() != "https"
            || !route.username().is_empty()
            || route.password().is_some()
            || route.query().is_some()
            || route.fragment().is_some()
            || route.host().is_none()
            || self.route.len() > 512
            || self.model.trim().is_empty()
            || self.model.len() > 255
            || !self.model.bytes().all(|byte| byte.is_ascii_graphic())
            || super::artifacts::looks_sensitive(&self.model)
            || self.version == 0
            || [
                self.id,
                self.experiment,
                self.trial,
                self.connection_id,
                self.profile_id,
            ]
            .into_iter()
            .any(|id| id.is_nil())
            || [
                self.connection_revision,
                self.route_revision,
                self.profile_revision,
                self.contract_revision,
            ]
            .into_iter()
            .any(|value| value <= 0)
            || self
                .credential_revision
                .is_some_and(|revision| revision <= 0)
            || self.not_before_ms < 0
            || self.expires_ms <= self.not_before_ms
            || !self.experiment_limit.finite()
            || !self.trial_limit.finite()
            || !self.ceiling.finite()
            || self.ceiling.requests != 1
            || self.ceiling.tokens == 0
            || !self.trial_limit.fits(self.experiment_limit)
            || !self.ceiling.fits(self.trial_limit)
            || !(1..=1024 * 1024).contains(&self.max_wire_bytes)
            || self.max_output_tokens == 0
            || i64::from(self.max_output_tokens) > self.ceiling.tokens
            || !valid_scopes(&self.purposes)
            || !valid_scopes(&self.data)
        {
            return Err(Refusal::Unapproved);
        }
        if self.transport == TransportClass::Https
            && (self.pricing.is_none()
                || matches!(
                    self.resource,
                    ResourceCondition::Unrestricted { lease: None }
                ))
        {
            return Err(Refusal::Unapproved);
        }
        if let Some(pricing) = &self.pricing {
            pricing.validate(self.max_output_tokens)?;
            if pricing.max_request_cost != self.ceiling.cost
                || pricing
                    .max_input_tokens
                    .checked_add(i64::from(self.max_output_tokens))
                    .is_none_or(|tokens| tokens > self.ceiling.tokens)
            {
                return Err(Refusal::Limit);
            }
        }
        Ok(())
    }

    fn matches(&self, claim: &Claim, now: i64) -> Result<(), Refusal> {
        if now < self.not_before_ms || now >= self.expires_ms {
            return Err(Refusal::Expired);
        }
        if !(self.id == claim.approval
            && self.version == claim.approval_version
            && self.experiment == claim.experiment
            && self.trial == claim.trial
            && self.phase == claim.phase
            && self.transport == claim.transport
            && self.route == claim.route
            && self.model == claim.model
            && self.connection_id == claim.connection_id
            && self.profile_id == claim.profile_id
            && self.connection_revision == claim.connection_revision
            && self.route_revision == claim.route_revision
            && self.profile_revision == claim.profile_revision
            && self.contract_revision == claim.contract_revision
            && self.credential_revision == claim.credential_revision
            && self.purposes.contains(&claim.purpose)
            && !claim.data.is_empty()
            && claim.data.iter().all(|scope| self.data.contains(scope))
            && (1..=self.max_wire_bytes).contains(&claim.wire_bytes)
            && claim.output_tokens <= self.max_output_tokens
            && claim.wire_digest.len() == 64
            && claim
                .wire_digest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            && !claim.execution.is_nil())
        {
            return Err(Refusal::Unapproved);
        }
        Ok(())
    }
}

#[derive(Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Totals {
    pub held: Amount,
    pub spent: Amount,
    pub confirmed_cost: i64,
    pub conservative_cost: i64,
    pub overrun_count: i64,
}

const SCHEMA: &str = "
    PRAGMA application_id=1296386099;
    PRAGMA user_version=1;
    CREATE TABLE scopes (
        id TEXT PRIMARY KEY, cost INTEGER NOT NULL, tokens INTEGER NOT NULL, requests INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE clock_floor (experiment TEXT PRIMARY KEY, utc_ms INTEGER NOT NULL) STRICT;
    CREATE TABLE leases (id TEXT PRIMARY KEY, body TEXT NOT NULL CHECK(json_valid(body))) STRICT;
    CREATE TABLE approvals (
        id TEXT NOT NULL, version INTEGER NOT NULL, body TEXT NOT NULL CHECK(json_valid(body)),
        PRIMARY KEY(id,version)
    ) STRICT;
    CREATE TABLE reservations (
        execution TEXT PRIMARY KEY, experiment TEXT NOT NULL, trial TEXT NOT NULL, approval TEXT NOT NULL,
        evidence TEXT NOT NULL CHECK(json_valid(evidence)),
        max_cost INTEGER NOT NULL CHECK(max_cost>=0), max_tokens INTEGER NOT NULL CHECK(max_tokens>=0),
        max_requests INTEGER NOT NULL CHECK(max_requests=1),
        usage_revision INTEGER CHECK(usage_revision>0),
        cost INTEGER CHECK(cost BETWEEN 0 AND max_cost),
        tokens INTEGER CHECK(tokens BETWEEN 0 AND max_tokens),
        requests INTEGER CHECK(requests=1),
        CHECK((usage_revision IS NULL AND cost IS NULL AND tokens IS NULL AND requests IS NULL)
            OR (usage_revision IS NOT NULL AND cost IS NOT NULL AND tokens IS NOT NULL AND requests IS NOT NULL))
    ) STRICT;
    CREATE INDEX reservations_exp ON reservations(experiment);
    CREATE INDEX reservations_trial ON reservations(trial);
";

const MONEY_SCHEMA: &str = "
    CREATE TABLE monetary_settlements (
        execution TEXT PRIMARY KEY REFERENCES reservations(execution),
        kind TEXT NOT NULL CHECK(kind IN ('Confirmed','Conservative'))
    ) STRICT;
    INSERT INTO monetary_settlements
        SELECT execution,'Conservative' FROM reservations WHERE usage_revision IS NOT NULL;
    PRAGMA user_version=2;
";

const PRICING_SCHEMA: &str = "
    CREATE TABLE pricing_contracts (
        id TEXT NOT NULL, version INTEGER NOT NULL, body TEXT NOT NULL CHECK(json_valid(body)),
        PRIMARY KEY(id,version)
    ) STRICT;
    CREATE TABLE pricing_units (
        experiment TEXT PRIMARY KEY, unit TEXT NOT NULL
    ) STRICT;
    PRAGMA user_version=3;
";

const FAULT_SCHEMA: &str = "
    CREATE TABLE monetary_overruns (
        execution TEXT NOT NULL REFERENCES reservations(execution),
        usage_revision INTEGER NOT NULL CHECK(usage_revision>0),
        PRIMARY KEY(execution,usage_revision)
    ) STRICT;
    PRAGMA user_version=4;
";

const EVIDENCE_SCHEMA: &str = "
    CREATE TABLE pricing_evidence (
        experiment TEXT NOT NULL, id TEXT NOT NULL, version INTEGER NOT NULL,
        digest TEXT NOT NULL, body TEXT NOT NULL CHECK(json_valid(body)),
        PRIMARY KEY(experiment,id,version)
    ) STRICT;
    PRAGMA user_version=5;
";

const ALLOCATION_SCHEMA: &str = "
    CREATE TABLE allocation_evidence (
        id TEXT PRIMARY KEY REFERENCES leases(id), digest TEXT NOT NULL,
        body TEXT NOT NULL CHECK(json_valid(body))
    ) STRICT;
    PRAGMA user_version=6;
";

const LEASE_SCHEMA: &str = "
    CREATE TABLE lease_states(id TEXT PRIMARY KEY REFERENCES leases(id),
        revision INTEGER NOT NULL CHECK(revision>0), state TEXT NOT NULL CHECK(state IN ('Active','OwnerLost','Released','Revoked')), owner TEXT) STRICT;
    INSERT INTO lease_states SELECT id,1,'Active',NULL FROM allocation_evidence;
    CREATE TABLE lease_events(operation TEXT PRIMARY KEY, lease TEXT NOT NULL REFERENCES lease_states(id),
        digest TEXT NOT NULL, terms TEXT NOT NULL CHECK(json_valid(terms)),receipt TEXT NOT NULL CHECK(json_valid(receipt))) STRICT;
    CREATE TABLE lease_owner_losses(lease TEXT NOT NULL,revision INTEGER NOT NULL,owner TEXT NOT NULL, PRIMARY KEY(lease,revision)) STRICT;
    CREATE TRIGGER lease_owner_lost AFTER UPDATE OF state ON lease_states
      WHEN NEW.state='OwnerLost' AND OLD.owner IS NOT NULL BEGIN
      INSERT INTO lease_owner_losses VALUES(NEW.id,NEW.revision,OLD.owner); END;
    PRAGMA user_version=7;
";

#[derive(Clone)]
pub(crate) struct Ledger(SqlitePool, std::path::PathBuf);

const RECONCILE_SCHEMA:&str="
    CREATE TABLE usage_reconciliations(operation TEXT PRIMARY KEY, execution TEXT NOT NULL REFERENCES reservations(execution),
        digest TEXT NOT NULL, terms TEXT NOT NULL CHECK(json_valid(terms)), old_value TEXT NOT NULL CHECK(json_valid(old_value)),
        receipt TEXT CHECK(receipt IS NULL OR json_valid(receipt))) STRICT;
    CREATE UNIQUE INDEX usage_pending ON usage_reconciliations(execution) WHERE receipt IS NULL;
    CREATE TABLE unsent_releases(execution TEXT PRIMARY KEY REFERENCES reservations(execution),
        operation TEXT UNIQUE NOT NULL REFERENCES usage_reconciliations(operation)) STRICT;
    PRAGMA user_version=8;
";
const HTTPS_APPROVAL_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS https_approval_terms (
        approval TEXT NOT NULL, version INTEGER NOT NULL, trial TEXT NOT NULL,
        phase INTEGER NOT NULL, context TEXT NOT NULL, digest TEXT NOT NULL,
        terms TEXT NOT NULL CHECK(json_valid(terms)),
        PRIMARY KEY(approval,version), FOREIGN KEY(approval,version) REFERENCES approvals(id,version)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS https_approval_operations (
        operation TEXT PRIMARY KEY, approval TEXT NOT NULL, version INTEGER NOT NULL, digest TEXT NOT NULL
    ) STRICT;
";

const MONITOR_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS managed_monitor_stops(
    lease TEXT PRIMARY KEY REFERENCES lease_states(id),trial TEXT NOT NULL,reason TEXT NOT NULL) STRICT;
    CREATE INDEX IF NOT EXISTS managed_monitor_stop_trial ON managed_monitor_stops(trial);";

impl Ledger {
    #[cfg(test)]
    pub async fn create(path: &Path, grant: &Grant) -> Result<Self, Refusal> {
        grant.validate()?;
        let ledger = Self::create_empty(path).await?;
        ledger.authorize(grant).await?;
        Ok(ledger)
    }

    pub(crate) async fn create_empty(path: &Path) -> Result<Self, Refusal> {
        Self::create_at(path, None).await
    }

    pub(super) async fn create_scoped(path: &Path, root: Uuid) -> Result<Self, Refusal> {
        Self::create_at(path, Some(root)).await
    }

    async fn create_at(path: &Path, root: Option<Uuid>) -> Result<Self, Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-create");
        #[cfg(test)]
        if crate::experiment::ir06::worker() {
            return Err(Refusal::Storage);
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    Refusal::Duplicate
                } else {
                    Refusal::Storage
                }
            })?;
        let pool = Self::connect(path).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-init");
        sqlx::raw_sql(SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(MONEY_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(PRICING_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(FAULT_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(EVIDENCE_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(ALLOCATION_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(LEASE_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(RECONCILE_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(MONITOR_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(HTTPS_APPROVAL_SCHEMA)
            .execute(&mut *tx)
            .await?;
        if let Some(root) = root {
            super::storage_binding::install_admission(&mut tx, root)
                .await
                .map_err(|_| Refusal::Storage)?;
        }
        tx.commit().await?;
        if root.is_some() {
            super::storage_binding::persist(&pool)
                .await
                .map_err(|_| Refusal::Storage)?;
        }
        Ok(Self(pool, path.to_owned()))
    }

    async fn connect(path: &Path) -> Result<SqlitePool, Refusal> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .synchronous(sqlx::sqlite::SqliteSynchronous::Full);
        Ok(SqlitePool::connect_with(options).await?)
    }

    pub async fn open(path: &Path) -> Result<Self, Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-open");
        #[cfg(test)]
        if crate::experiment::ir06::worker() {
            return Err(Refusal::Storage);
        }
        let pool = Self::connect(path).await?;
        let kind: i64 = sqlx::query_scalar("PRAGMA application_id")
            .fetch_one(&pool)
            .await?;
        if kind != 1296386099 {
            return Err(Refusal::Storage);
        }
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut *tx)
            .await?;
        #[cfg(test)]
        if (1..8).contains(&version) {
            crate::experiment::ir06::hit("ledger-migrate");
        }
        match version {
            1 => {
                sqlx::raw_sql(MONEY_SCHEMA).execute(&mut *tx).await?;
                sqlx::raw_sql(PRICING_SCHEMA).execute(&mut *tx).await?;
            }
            2 => {
                sqlx::raw_sql(PRICING_SCHEMA).execute(&mut *tx).await?;
            }
            3..=8 => {}
            _ => return Err(Refusal::Storage),
        }
        if version < 4 {
            sqlx::raw_sql(FAULT_SCHEMA).execute(&mut *tx).await?;
        }
        if version < 5 {
            sqlx::raw_sql(EVIDENCE_SCHEMA).execute(&mut *tx).await?;
        }
        if version < 6 {
            sqlx::raw_sql(ALLOCATION_SCHEMA).execute(&mut *tx).await?;
        }
        if version < 7 {
            sqlx::raw_sql(LEASE_SCHEMA).execute(&mut *tx).await?;
        }
        if version < 8 {
            sqlx::raw_sql(RECONCILE_SCHEMA).execute(&mut *tx).await?;
        }
        sqlx::raw_sql(MONITOR_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(HTTPS_APPROVAL_SCHEMA)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Self(pool, path.to_owned()))
    }

    pub(crate) async fn close(&self) {
        self.0.close().await;
    }

    pub async fn load_grant(&self, reference: Uuid, version: u32) -> Result<Grant, Refusal> {
        let body: String =
            sqlx::query_scalar("SELECT a.body FROM approvals a WHERE a.id=? AND a.version=? AND a.version=(SELECT max(b.version) FROM approvals b WHERE b.id=a.id)")
                .bind(reference.to_string())
                .bind(version)
                .fetch_optional(&self.0)
                .await?
                .ok_or(Refusal::Unapproved)?;
        let grant: Grant = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
        grant.validate()?;
        Ok(grant)
    }

    pub async fn authorize(&self, grant: &Grant) -> Result<(), Refusal> {
        grant.validate()?;
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        Self::insert_grant(&mut tx, grant).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn authorize_https(
        &self,
        grant: &Grant,
        proof: &super::approval::Proof,
        operation: Uuid,
    ) -> Result<(), Refusal> {
        grant.validate()?;
        if grant.transport != TransportClass::Https {
            return Err(Refusal::Unapproved);
        }
        let id = grant.id.to_string();
        let trial = grant.trial.to_string();
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT context FROM https_approval_terms WHERE approval=? AND version=?",
        )
        .bind(&id)
        .bind(grant.version)
        .fetch_optional(&mut *tx)
        .await?;
        if existing.is_none() {
            let legacy: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM approvals WHERE id=? AND version=?)",
            )
            .bind(&id)
            .bind(grant.version)
            .fetch_one(&mut *tx)
            .await?;
            if legacy {
                return Err(Refusal::Unapproved);
            }
        }
        Self::insert_grant(&mut tx, grant).await?;
        sqlx::query(
            "INSERT INTO https_approval_terms VALUES(?,?,?,?,?,?,?) ON CONFLICT DO NOTHING",
        )
        .bind(&id)
        .bind(grant.version)
        .bind(&trial)
        .bind(grant.phase)
        .bind(&proof.context)
        .bind(&proof.digest)
        .bind(&proof.terms)
        .execute(&mut *tx)
        .await?;
        let matching: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM https_approval_terms WHERE approval=? AND version=? AND trial=?
                 AND phase=? AND context=? AND digest=? AND terms=?)"
        ).bind(&id).bind(grant.version).bind(&trial).bind(grant.phase).bind(&proof.context)
            .bind(&proof.digest).bind(&proof.terms).fetch_one(&mut *tx).await?;
        if !matching {
            return Err(Refusal::Unapproved);
        }
        let operation = operation.to_string();
        sqlx::query("INSERT INTO https_approval_operations VALUES(?,?,?,?) ON CONFLICT DO NOTHING")
            .bind(&operation)
            .bind(&id)
            .bind(grant.version)
            .bind(&proof.digest)
            .execute(&mut *tx)
            .await?;
        let replay: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM https_approval_operations WHERE operation=? AND approval=? AND version=? AND digest=?)"
        ).bind(&operation).bind(&id).bind(grant.version).bind(&proof.digest).fetch_one(&mut *tx).await?;
        if !replay {
            return Err(Refusal::Unapproved);
        }
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn require_https_approval(
        &self,
        grant: &Grant,
        context: &str,
    ) -> Result<(), Refusal> {
        let mut conn = self.0.acquire().await?;
        Self::check_https_approval(&mut conn, grant, context).await
    }

    async fn check_https_approval(
        conn: &mut sqlx::SqliteConnection,
        grant: &Grant,
        context: &str,
    ) -> Result<(), Refusal> {
        let found: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM https_approval_terms WHERE approval=? AND version=? AND trial=? AND phase=? AND context=?)"
        ).bind(grant.id.to_string()).bind(grant.version).bind(grant.trial.to_string())
            .bind(grant.phase).bind(context).fetch_one(conn).await?;
        if found {
            Ok(())
        } else {
            Err(Refusal::Unapproved)
        }
    }

    async fn insert_grant(tx: &mut Transaction<'_, Sqlite>, grant: &Grant) -> Result<(), Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-write");
        #[cfg(test)]
        crate::experiment::ir06::hit("grant-register");
        let experiment = grant.experiment.to_string();
        let unit = grant.pricing.as_ref().map_or_else(
            || "fixture".to_owned(),
            |pricing| format!("{}:{}", pricing.currency, pricing.minor_unit_exponent),
        );
        let old_unpriced: bool = sqlx::query_scalar(
            "SELECT EXISTS(
            SELECT 1 FROM approvals WHERE json_extract(body,'$.experiment')=?
              AND json_extract(body,'$.pricing') IS NULL)",
        )
        .bind(&experiment)
        .fetch_one(&mut **tx)
        .await?;
        if old_unpriced && grant.pricing.is_some() {
            return Err(Refusal::Unapproved);
        }
        sqlx::query("INSERT INTO pricing_units VALUES(?,?) ON CONFLICT DO NOTHING")
            .bind(&experiment)
            .bind(&unit)
            .execute(&mut **tx)
            .await?;
        let existing: String =
            sqlx::query_scalar("SELECT unit FROM pricing_units WHERE experiment=?")
                .bind(&experiment)
                .fetch_one(&mut **tx)
                .await?;
        if existing != unit {
            return Err(Refusal::Unapproved);
        }
        if let Some(pricing) = &grant.pricing {
            let card = serde_json::to_string(pricing).map_err(|_| Refusal::Storage)?;
            sqlx::query("INSERT INTO pricing_contracts VALUES(?,?,?) ON CONFLICT DO NOTHING")
                .bind(pricing.id.to_string())
                .bind(pricing.version)
                .bind(&card)
                .execute(&mut **tx)
                .await?;
            let stored: String =
                sqlx::query_scalar("SELECT body FROM pricing_contracts WHERE id=? AND version=?")
                    .bind(pricing.id.to_string())
                    .bind(pricing.version)
                    .fetch_one(&mut **tx)
                    .await?;
            if stored != card {
                return Err(Refusal::Unapproved);
            }
        }
        for (key, amount) in [
            (
                format!("experiment:{}", grant.experiment),
                grant.experiment_limit,
            ),
            (format!("trial:{}", grant.trial), grant.trial_limit),
        ] {
            sqlx::query("INSERT INTO scopes VALUES(?,?,?,?) ON CONFLICT(id) DO NOTHING")
                .bind(&key)
                .bind(amount.cost)
                .bind(amount.tokens)
                .bind(amount.requests)
                .execute(&mut **tx)
                .await?;
            let row = sqlx::query("SELECT cost,tokens,requests FROM scopes WHERE id=?")
                .bind(&key)
                .fetch_one(&mut **tx)
                .await?;
            if read_amount(&row, 0)? != amount {
                return Err(Refusal::Unapproved);
            }
        }
        let body = serde_json::to_string(grant).map_err(|_| Refusal::Storage)?;
        sqlx::query("INSERT INTO approvals VALUES(?,?,?) ON CONFLICT(id,version) DO NOTHING")
            .bind(grant.id.to_string())
            .bind(grant.version)
            .bind(&body)
            .execute(&mut **tx)
            .await?;
        let stored: String =
            sqlx::query_scalar("SELECT a.body FROM approvals a WHERE a.id=? AND a.version=? AND a.version=(SELECT max(b.version) FROM approvals b WHERE b.id=a.id)")
                .bind(grant.id.to_string())
                .bind(grant.version)
                .fetch_one(&mut **tx)
                .await?;
        if stored != body {
            return Err(Refusal::Unapproved);
        }
        Ok(())
    }

    #[cfg(test)]
    pub async fn reserve(&self, claim: &Claim, now: i64) -> Result<(), Refusal> {
        self.reserve_with_owner(claim, None, || Ok(now)).await
    }

    #[cfg(test)]
    pub(crate) async fn reserve_with_owner(
        &self,
        claim: &Claim,
        owner: Option<Uuid>,
        clock: impl FnOnce() -> Result<i64, Refusal>,
    ) -> Result<(), Refusal> {
        self.reserve_inner(claim, owner, None, clock).await
    }

    async fn reserve_wire(
        &self,
        claim: &Claim,
        owner: Option<Uuid>,
        context: Option<&str>,
        clock: impl FnOnce() -> Result<i64, Refusal>,
    ) -> Result<(), Refusal> {
        if (claim.transport == TransportClass::Https) != context.is_some() {
            return Err(Refusal::Unapproved);
        }
        // The dispatch task carries this transaction through nested gateway
        // futures. Keep its state off the default Windows Tokio worker stack.
        Box::pin(self.reserve_inner(claim, owner, context, clock)).await
    }

    async fn reserve_inner(
        &self,
        claim: &Claim,
        owner: Option<Uuid>,
        context: Option<&str>,
        clock: impl FnOnce() -> Result<i64, Refusal>,
    ) -> Result<(), Refusal> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        #[cfg(test)]
        crate::experiment::ir06::hit("external-reserve");
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-write");
        let now = clock()?;
        let id = claim.execution.to_string();
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reservations WHERE execution=?)")
                .bind(&id)
                .fetch_one(&mut *tx)
                .await?;
        if exists {
            return Err(Refusal::Duplicate);
        }
        let body: String =
            sqlx::query_scalar("SELECT a.body FROM approvals a WHERE a.id=? AND a.version=? AND a.version=(SELECT max(b.version) FROM approvals b WHERE b.id=a.id)")
                .bind(claim.approval.to_string())
                .bind(claim.approval_version)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(Refusal::Unapproved)?;
        let grant: Grant = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
        grant.validate()?;
        grant.matches(claim, now)?;
        if let Some(context) = context {
            Self::check_https_approval(&mut tx, &grant, context).await?;
        }
        Self::require_pricing_evidence(&mut tx, &grant).await?;
        let changed = sqlx::query(
            "INSERT INTO clock_floor VALUES(?,?)
            ON CONFLICT(experiment) DO UPDATE SET utc_ms=excluded.utc_ms
            WHERE clock_floor.utc_ms<=excluded.utc_ms",
        )
        .bind(claim.experiment.to_string())
        .bind(now)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if changed != 1 {
            return Err(Refusal::Expired);
        }
        self.available_for(&mut tx, &grant, now).await?;
        if let (Some(id), Some(owner)) = (grant.resource.lease_id(), owner) {
            let changed=sqlx::query("UPDATE lease_states SET owner=? WHERE id=? AND state='Active' AND (owner IS NULL OR owner=?)")
                .bind(owner.to_string()).bind(id.to_string()).bind(owner.to_string()).execute(&mut *tx).await?.rows_affected();
            if changed == 0 {
                let governed: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM lease_states WHERE id=?)")
                        .bind(id.to_string())
                        .fetch_one(&mut *tx)
                        .await?;
                if governed || grant.transport == TransportClass::Https {
                    return Err(Refusal::ResourceUnavailable);
                }
            }
        }
        let experiment = grant.experiment.to_string();
        let trial = grant.trial.to_string();
        if grant.issuer_public_key.is_some() {
            let lease = grant
                .resource
                .lease_id()
                .ok_or(Refusal::ResourceUnavailable)?;
            sqlx::query("INSERT INTO managed_last_dispatch VALUES(?,?,?) ON CONFLICT(lease) DO UPDATE SET execution=excluded.execution,claimed_ms=excluded.claimed_ms").bind(lease.to_string()).bind(claim.execution.to_string()).bind(now).execute(&mut *tx).await?;
        }
        let evidence = serde_json::to_string(claim).map_err(|_| Refusal::Storage)?;
        sqlx::query("INSERT INTO reservations VALUES(?,?,?,?,?,?,?,?,NULL,NULL,NULL,NULL)")
            .bind(id)
            .bind(experiment)
            .bind(trial)
            .bind(claim.approval.to_string())
            .bind(evidence)
            .bind(grant.ceiling.cost)
            .bind(grant.ceiling.tokens)
            .bind(grant.ceiling.requests)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn preflight(&self, grant: &Grant, now: i64) -> Result<(), Refusal> {
        let mut tx = self.0.begin().await?;
        grant.validate()?;
        let floor: Option<i64> =
            sqlx::query_scalar("SELECT utc_ms FROM clock_floor WHERE experiment=?")
                .bind(grant.experiment.to_string())
                .fetch_optional(&mut *tx)
                .await?;
        if now < grant.not_before_ms || now >= grant.expires_ms || floor.is_some_and(|f| now < f) {
            return Err(Refusal::Expired);
        }
        Self::require_pricing_evidence(&mut tx, grant).await?;
        self.available_for(&mut tx, grant, now).await
    }

    async fn available_for(
        &self,
        tx: &mut sqlx::SqliteConnection,
        grant: &Grant,
        now: i64,
    ) -> Result<(), Refusal> {
        let stopped: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM managed_monitor_stops WHERE trial=?)")
                .bind(grant.trial.to_string())
                .fetch_one(&mut *tx)
                .await?;
        if stopped {
            return Err(Refusal::ResourceUnavailable);
        }
        if grant.issuer_public_key.is_some() {
            let marker = self
                .1
                .with_file_name(format!("monitor-stop-{}-{}", grant.experiment, grant.trial));
            match std::fs::symlink_metadata(marker) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                _ => return Err(Refusal::ResourceUnavailable),
            }
        }
        resources::admit(tx, grant, now).await?;
        let experiment = grant.experiment.to_string();
        let trial = grant.trial.to_string();
        let unresolved: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM reservations r WHERE experiment=? AND
              ((usage_revision IS NULL AND NOT EXISTS(SELECT 1 FROM unsent_releases s WHERE s.execution=r.execution)) OR EXISTS(SELECT 1 FROM monetary_overruns m WHERE m.execution=r.execution)
                OR EXISTS(SELECT 1 FROM usage_reconciliations h WHERE h.execution=r.execution AND h.receipt IS NULL)))",
        ).bind(&experiment).fetch_one(&mut *tx).await?;
        if unresolved {
            return Err(Refusal::Unresolved);
        }
        let total = Self::sum(tx, Some(&experiment), None).await?;
        if !grant.ceiling.fits(
            grant
                .experiment_limit
                .remaining(total.held.add(total.spent)?)?,
        ) {
            return Err(Refusal::Limit);
        }
        let total = Self::sum(tx, None, Some(&trial)).await?;
        if !grant
            .ceiling
            .fits(grant.trial_limit.remaining(total.held.add(total.spent)?)?)
        {
            return Err(Refusal::Limit);
        }

        Ok(())
    }

    #[cfg(test)]
    pub async fn settle(&self, claim: &Claim, facts: Option<(i64, Amount)>) -> Result<(), Refusal> {
        let (revision, value) = facts.ok_or(Refusal::MissingEvidence)?;
        self.settle_cost(
            claim,
            revision,
            value.tokens,
            Cost::Conservative(value.cost),
            None,
        )
        .await
    }

    async fn settle_cost(
        &self,
        claim: &Claim,
        revision: i64,
        tokens: i64,
        cost: Cost,
        operation: Option<Uuid>,
    ) -> Result<(), Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-settle");
        let value = Amount {
            cost: cost.amount(),
            tokens,
            requests: 1,
        };
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let mut connection = &mut *tx;
        self.settle_in(
            &mut connection,
            claim,
            revision,
            value,
            cost.classification(),
            operation,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn settle_in(
        &self,
        conn: &mut sqlx::SqliteConnection,
        claim: &Claim,
        revision: i64,
        value: Amount,
        monetary_kind: &str,
        operation: Option<Uuid>,
    ) -> Result<(), Refusal> {
        let row = sqlx::query(
            "SELECT max_cost,max_tokens,max_requests,usage_revision,cost,tokens,requests,evidence
             FROM reservations WHERE execution=?",
        )
        .bind(claim.execution.to_string())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(Refusal::MissingEvidence)?;
        let evidence = serde_json::to_string(claim).map_err(|_| Refusal::Storage)?;
        let prior: Option<i64> = row.try_get(3)?;
        if row.try_get::<String, _>(7)? != evidence
            || revision <= 0
            || !value.finite()
            || !value.fits(read_amount(&row, 0)?)
        {
            return Err(Refusal::MissingEvidence);
        }
        if let Some(current) = prior {
            let kind: String =
                sqlx::query_scalar("SELECT kind FROM monetary_settlements WHERE execution=?")
                    .bind(claim.execution.to_string())
                    .fetch_one(&mut *conn)
                    .await?;
            if current == revision && read_amount(&row, 4)? == value && kind == monetary_kind {
                return Ok(());
            }
            if current >= revision || operation.is_none() {
                return Err(Refusal::MissingEvidence);
            }
        }
        let pending: Option<String> = sqlx::query_scalar(
            "SELECT operation FROM usage_reconciliations WHERE execution=? AND receipt IS NULL",
        )
        .bind(claim.execution.to_string())
        .fetch_optional(&mut *conn)
        .await?;
        if pending != operation.map(|id| id.to_string()) {
            return Err(Refusal::MissingEvidence);
        }
        let unsent: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM unsent_releases WHERE execution=?)")
                .bind(claim.execution.to_string())
                .fetch_one(&mut *conn)
                .await?;
        if unsent {
            return Err(Refusal::MissingEvidence);
        }
        sqlx::query(
            "UPDATE reservations SET usage_revision=?,cost=?,tokens=?,requests=? WHERE execution=?",
        )
        .bind(revision)
        .bind(value.cost)
        .bind(value.tokens)
        .bind(value.requests)
        .bind(claim.execution.to_string())
        .execute(&mut *conn)
        .await?;
        sqlx::query("INSERT INTO monetary_settlements VALUES(?,?) ON CONFLICT(execution) DO UPDATE SET kind=excluded.kind")
            .bind(claim.execution.to_string())
            .bind(monetary_kind)
            .execute(conn)
            .await?;
        Ok(())
    }

    async fn record_overrun(&self, claim: &Claim, revision: i64) -> Result<(), Refusal> {
        let request = serde_json::to_string(claim).map_err(|_| Refusal::Storage)?;
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM reservations WHERE execution=? AND evidence=?)",
        )
        .bind(claim.execution.to_string())
        .bind(request)
        .fetch_one(&mut *tx)
        .await?;
        if !exists || revision <= 0 {
            return Err(Refusal::MissingEvidence);
        }
        sqlx::query("INSERT INTO monetary_overruns VALUES(?,?) ON CONFLICT DO NOTHING")
            .bind(claim.execution.to_string())
            .bind(revision)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn read_claim(&self, execution: &str) -> Result<Claim, Refusal> {
        let evidence: String =
            sqlx::query_scalar("SELECT evidence FROM reservations WHERE execution=?")
                .bind(execution)
                .fetch_optional(&self.0)
                .await?
                .ok_or(Refusal::MissingEvidence)?;
        serde_json::from_str(&evidence).map_err(|_| Refusal::Storage)
    }

    pub async fn totals(&self, trial: &Uuid) -> Result<Totals, Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-summary");
        let mut connection = self.0.acquire().await?;
        Self::sum(&mut connection, None, Some(&trial.to_string())).await
    }

    async fn sum(
        conn: &mut sqlx::SqliteConnection,
        experiment: Option<&str>,
        trial: Option<&str>,
    ) -> Result<Totals, Refusal> {
        let row = sqlx::query(
            "SELECT coalesce(sum(CASE WHEN usage_revision IS NULL THEN max_cost END),0),
                    coalesce(sum(CASE WHEN usage_revision IS NULL THEN max_tokens END),0),
                    coalesce(sum(CASE WHEN usage_revision IS NULL THEN max_requests END),0),
                    coalesce(sum(cost),0),coalesce(sum(tokens),0),coalesce(sum(requests),0),
                    coalesce(sum(CASE WHEN m.kind='Confirmed' THEN cost END),0),
                    coalesce(sum(CASE WHEN m.kind='Conservative' THEN cost END),0),
                    coalesce(sum(EXISTS (SELECT 1 FROM monetary_overruns o WHERE o.execution=r.execution)),0)
             FROM reservations r LEFT JOIN monetary_settlements m USING(execution)
             WHERE (experiment=? OR trial=?) AND NOT EXISTS(SELECT 1 FROM unsent_releases n WHERE n.execution=r.execution)",
        )
        .bind(experiment)
        .bind(trial)
        .fetch_one(conn)
        .await?;
        Ok(Totals {
            held: read_amount(&row, 0)?,
            spent: read_amount(&row, 3)?,
            confirmed_cost: row.try_get(6)?,
            conservative_cost: row.try_get(7)?,
            overrun_count: row.try_get(8)?,
        })
    }
}

fn read_amount(row: &sqlx::sqlite::SqliteRow, index: usize) -> Result<Amount, Refusal> {
    Ok(Amount {
        cost: row.try_get(index)?,
        tokens: row.try_get(index + 1)?,
        requests: row.try_get(index + 2)?,
    })
}
