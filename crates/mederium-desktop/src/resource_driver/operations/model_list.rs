//! Fixed one-shot model GET. Discovery is never capability/price evidence.
use super::{routes::route_observation_error, *};
use crate::{
    credential_commands::DispatchCredentialRef,
    model_catalog::DiscoveredModel,
    network_observation::{
        observe_route, AddressResolver, NativeNetworkSource, NetworkSource, OsAddressResolver,
    },
    route_policy::AuthMode,
    storage::SqliteStore,
    transport::{
        ModelEndpoint, PinnedTransport, RequestEvidence, TransportFailure, TransportLimits,
    },
};
use std::time::Duration;
/// Native-only input. Neither the endpoint nor HTTP options are caller supplied.
pub(crate) struct ModelListRequest {
    id: String,
    connection: String,
    revision: i64,
}
impl ModelListRequest {
    pub(crate) fn new(id: &str, connection: &str, revision: i64) -> Result<Self, Error> {
        if uuid::Uuid::parse_str(id).is_err() || revision <= 0 {
            return Err(Error::InvalidInput);
        }
        mederium_domain::configuration::ConnectionId::parse(connection)?;
        Ok(Self {
            id: id.into(),
            connection: connection.into(),
            revision,
        })
    }
}
struct NativeModelListWork(ModelListRequest);
impl ResourceStoppedBackend for NativeModelListWork {
    type Output = Vec<DiscoveredModel>;
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<Self::Output, ResourceGatewayFailure> {
        execute_model_list_with(
            store,
            self.0,
            &OsAddressResolver,
            &NativeNetworkSource,
            clock,
            &flight,
            cancel,
        )
        .await
        .map_err(Into::into)
    }
}
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn list_connection_models(
        &self,
        request: &str,
        connection: &str,
        revision: i64,
        native_enabled: bool,
    ) -> Result<Vec<DiscoveredModel>, Error> {
        let lease = self.lease()?;
        self.list_connection_models_leased(request, connection, revision, native_enabled, lease)
            .await
    }
    pub async fn list_connection_models_scoped(
        &self,
        request: &str,
        connection: &str,
        revision: i64,
        native_enabled: bool,
        context: &OperationContext,
    ) -> Result<Vec<DiscoveredModel>, Error> {
        let lease = self.lease()?;
        self.check_context(context, &lease)?;
        self.list_connection_models_leased(request, connection, revision, native_enabled, lease)
            .await
    }
    async fn list_connection_models_leased(
        &self,
        request: &str,
        connection: &str,
        revision: i64,
        native_enabled: bool,
        lease: Lease<'_>,
    ) -> Result<Vec<DiscoveredModel>, Error> {
        if !native_enabled {
            return Err(Error::GateClosed);
        }
        let request = ModelListRequest::new(request, connection, revision)?;
        let session = ResourceNetworkSession::native()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        state.clear_stopped_handles();
        self.admission.activate();
        let admission = self.admission.permit();
        drop(state);
        let models = self
            .run_stopped_leased(
                NativeModelListWork(request),
                session,
                admission,
                native_enabled,
                &lease,
            )
            .await
            .map_err(|e| match e {
                ResourceGatewayFailure::Admission(e) => e,
                _ => Error::GateClosed,
            })?;
        if self
            .store
            .catalog()
            .await?
            .connections
            .iter()
            .all(|c| c.id != connection || c.revision != revision)
        {
            return Err(Error::Conflict);
        }
        Ok(models)
    }
}
/// The same native route/auth/one-shot transport implementation is used by the
/// product backend and fixed local tests. No generic HTTP command reaches IPC.
pub(crate) async fn execute_model_list_with<
    R: AddressResolver,
    N: NetworkSource,
    P: DispatchPermit,
>(
    store: &Generation2Store,
    request: ModelListRequest,
    resolver: &R,
    network: &N,
    clock: &ResourceClockSession,
    flight: &P,
    mut cancel: watch::Receiver<bool>,
) -> Result<Vec<DiscoveredModel>, Error> {
    if !flight.is_current() || *cancel.borrow() {
        return Err(Error::GateClosed);
    }
    if let Some((connection, revision)) = sqlx::query_as::<_, (String, i64)>(
        "SELECT connection_id,connection_revision FROM resource_model_list_claims WHERE id=?",
    )
    .bind(&request.id)
    .fetch_optional(&store.resources().pool)
    .await
    .map_err(storage)?
    {
        return Err(
            if connection == request.connection && revision == request.revision {
                Error::AlreadySent
            } else {
                Error::Conflict
            },
        );
    }
    let connection = store
        .catalog()
        .await?
        .connections
        .into_iter()
        .find(|c| c.id == request.connection && c.revision == request.revision)
        .ok_or(Error::Conflict)?;
    let mut tx = store.resources().pool.begin().await.map_err(storage)?;
    let saved = SqliteStore::approved_route_in(&mut tx, &connection.id, connection.revision)
        .await
        .map_err(model_list_approval_error)?;
    let consent: i64 = sqlx::query_scalar(
        "SELECT max(revision) FROM connection_route_approvals WHERE connection_id=?",
    )
    .bind(&connection.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    let route = crate::dispatch_permit::guard(
        flight,
        observe_route(
            resolver,
            network,
            &connection.url,
            saved.interface(),
            Duration::from_secs(10),
        ),
    )
    .await
    .map_err(|_| Error::GateClosed)?
    .map_err(route_observation_error)?;
    let approval = store
        .native_catalog()
        .connection_route_approval(&connection.id, connection.revision, consent, &route)
        .await
        .map_err(model_list_approval_error)?;
    let limits = TransportLimits {
        connect: Duration::from_secs(10),
        body_idle: Duration::from_secs(5),
        total: Duration::from_secs(20),
        max_body: 2 * 1024 * 1024,
    };
    let transport = match connection.auth_mode.as_str() {
        "none" => PinnedTransport::new_at_endpoint(
            &approval,
            &route,
            AuthMode::None,
            consent,
            limits,
            ModelEndpoint::Models,
        ),
        "bearer" => {
            let credential = store.credential_state(&connection.id).await?;
            PinnedTransport::authenticated_generation2_at_endpoint(
                store,
                &approval,
                &route,
                &DispatchCredentialRef {
                    connection_id: connection.id.clone(),
                    connection_revision: connection.revision,
                    credential_revision: credential.revision,
                    consent_revision: consent,
                },
                limits,
                ModelEndpoint::Models,
            )
            .await
        }
        _ => return Err(Error::GateClosed),
    }
    .map_err(model_list_transport_error)?;
    if !flight.is_current() || *cancel.borrow() {
        return Err(Error::GateClosed);
    }
    let utc = clock.observed_reading().ok_or(Error::GateClosed)?.utc_ms;
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(storage)?;
    let current: i64 = sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
        .bind(&connection.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
    if current != connection.revision {
        return Err(Error::Conflict);
    }
    let context:Option<(String,Option<String>)>=sqlx::query_as("SELECT w.id,s.current_period FROM worlds w LEFT JOIN world_token_settings s ON s.world_id=w.id WHERE w.singleton=1").fetch_optional(&mut *tx).await.map_err(storage)?;
    let (world, period) = context.map(|(w, p)| (Some(w), p)).unwrap_or((None, None));
    sqlx::query("INSERT INTO resource_model_list_claims(id,connection_id,connection_revision,connection_name,created_ms,world_id,period_id) VALUES(?,?,?,?,?,?,?)").bind(&request.id).bind(&connection.id).bind(connection.revision).bind(&connection.name).bind(utc).bind(world).bind(period).execute(&mut *tx).await.map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    // The claim is durable before GET. A crash without an outcome is possible
    // metadata HTTP, never a fabricated zero or an automatically replayed ID.
    let (status, http_status, result) = match transport.get_models(&mut cancel, flight).await {
        Ok(response) => {
            let code = response.status;
            let result = if (200..300).contains(&code) {
                response
                    .into_models()
                    .map_err(|_| Error::ModelListResponseInvalid)
            } else {
                Err(model_list_http_error(code))
            };
            (
                if result.is_ok() {
                    "Completed"
                } else {
                    "Failed"
                },
                Some(code),
                result,
            )
        }
        Err(error) => {
            let cause = model_list_transport_error(error.kind);
            match error.evidence {
                RequestEvidence::NotDispatched => ("Unsent", None, Err(cause)),
                RequestEvidence::Unknown => ("Unknown", None, Err(cause)),
                RequestEvidence::ResponseHeaders { status } => (
                    "Failed",
                    Some(status),
                    Err(if (200..300).contains(&status) {
                        cause
                    } else {
                        model_list_http_error(status)
                    }),
                ),
            }
        }
    };
    let count = result.as_ref().ok().map(|models| models.len() as i64);
    sqlx::query("INSERT INTO resource_model_list_outcomes(request_id,status,http_status,model_count) VALUES(?,?,?,?)").bind(&request.id).bind(status).bind(http_status.map(i64::from)).bind(count).execute(&store.resources().pool).await.map_err(storage)?;
    if !flight.is_current() || *cancel.borrow() {
        return Err(Error::GateClosed);
    }
    result
}

fn model_list_approval_error(error: Error) -> Error {
    match error {
        Error::GateClosed => Error::RouteApprovalRequired,
        other => other,
    }
}

fn model_list_http_error(status: u16) -> Error {
    match status {
        401 | 403 => Error::ModelListAuthenticationRejected,
        404 => Error::ModelListEndpointNotFound,
        _ => Error::ModelListHttpRejected,
    }
}

fn model_list_transport_error(error: TransportFailure) -> Error {
    match error {
        TransportFailure::Connect
        | TransportFailure::ConnectionInterrupted
        | TransportFailure::BodyRead => Error::ModelListCommunicationFailed,
        TransportFailure::BodyIdleTimeout | TransportFailure::TotalTimeout => {
            Error::ConnectionTimedOut
        }
        TransportFailure::CredentialUnavailable => Error::CredentialUnavailable,
        TransportFailure::BodyTooLarge => Error::ModelListResponseInvalid,
        _ => Error::GateClosed,
    }
}
