use crate as mederium_desktop;
use mederium_desktop::{
    catalog::ConnectionDto,
    generation2::Generation2Store,
    route_consents::RouteConsentService,
    route_policy::{AuthMode, PlaintextConsent, RouteSnapshot},
};
use mederium_domain::Error;

fn route(last: u8) -> RouteSnapshot {
    RouteSnapshot::new(
        "http://fixture.local:8888/v1",
        &[format!("192.168.8.{last}:8888").parse().unwrap()],
        "fixture-network",
        Some(7),
    )
    .unwrap()
}
async fn fixture() -> (Generation2Store, ConnectionDto, RouteConsentService) {
    let store = Generation2Store::memory().await.unwrap();
    let mut connection = ConnectionDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "fixture".into(),
        url: "http://fixture.local:8888/v1".into(),
        auth_mode: "none".into(),
        revision: 0,
    };
    store.save_connection(connection.clone()).await.unwrap();
    connection.revision = 1;
    (store, connection, RouteConsentService::new())
}
#[tokio::test]
async fn plaintext_requires_explicit_consent_and_exact_native_route_binding() {
    let (store, connection, service) = fixture().await;
    let review = service
        .review(store.native_catalog(), &connection.id, 1, &route(2), 100)
        .await
        .unwrap();
    assert_eq!(review.addresses, vec!["192.168.8.2:8888"]);
    assert!(review.plaintext);
    assert_eq!(review.auth_mode, "none");
    let command = uuid::Uuid::new_v4().to_string();
    assert!(matches!(
        service
            .approve_generation2(
                &store,
                &command,
                &review.review_id,
                PlaintextConsent::Denied,
                &route(2),
                101
            )
            .await,
        Err(Error::ConnectionRouteBlocked)
    ));
    let receipt = service
        .approve_generation2(
            &store,
            &command,
            &review.review_id,
            PlaintextConsent::BodyOnly,
            &route(2),
            102,
        )
        .await
        .unwrap();
    assert_eq!(receipt.revision, 1);
    assert!(!receipt.replayed);
    let approved = store
        .native_catalog()
        .connection_route_approval(&connection.id, 1, 1, &route(2))
        .await
        .unwrap();
    approved.revalidate(&route(2), AuthMode::None, 1).unwrap();
    assert!(matches!(
        store
            .native_catalog()
            .connection_route_approval(&connection.id, 1, 1, &route(3))
            .await,
        Err(Error::GateClosed)
    ));
}
#[tokio::test]
async fn expired_or_changed_reviews_cannot_approve_and_receipt_replay_never_reactivates() {
    let (store, connection, service) = fixture().await;
    let expired = service
        .review(store.native_catalog(), &connection.id, 1, &route(2), 0)
        .await
        .unwrap();
    assert!(matches!(
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &expired.review_id,
                PlaintextConsent::BodyOnly,
                &route(2),
                120001
            )
            .await,
        Err(Error::RouteReviewExpired)
    ));
    let first = service
        .review(store.native_catalog(), &connection.id, 1, &route(2), 120002)
        .await
        .unwrap();
    assert!(matches!(
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &first.review_id,
                PlaintextConsent::BodyOnly,
                &route(3),
                120003
            )
            .await,
        Err(Error::ConnectionRouteChanged)
    ));
    let command = uuid::Uuid::new_v4().to_string();
    service
        .approve_generation2(
            &store,
            &command,
            &first.review_id,
            PlaintextConsent::BodyOnly,
            &route(2),
            120004,
        )
        .await
        .unwrap();
    let next = service
        .review(store.native_catalog(), &connection.id, 1, &route(3), 120005)
        .await
        .unwrap();
    let latest = service
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &next.review_id,
            PlaintextConsent::BodyOnly,
            &route(3),
            120006,
        )
        .await
        .unwrap();
    assert_eq!(latest.revision, 2);
    let restarted = RouteConsentService::new();
    let replay = restarted
        .approve_generation2(
            &store,
            &command,
            &first.review_id,
            PlaintextConsent::BodyOnly,
            &route(2),
            120007,
        )
        .await
        .unwrap();
    assert!(replay.replayed);
    assert_eq!(replay.revision, 1);
    assert!(matches!(
        restarted
            .approve_generation2(
                &store,
                &command,
                &first.review_id,
                PlaintextConsent::DedicatedKeyAndBody,
                &route(2),
                120007
            )
            .await,
        Err(Error::Conflict)
    ));
    assert!(matches!(
        store
            .native_catalog()
            .connection_route_approval(&connection.id, 1, 1, &route(2))
            .await,
        Err(Error::GateClosed)
    ));
    store
        .native_catalog()
        .connection_route_approval(&connection.id, 1, 2, &route(3))
        .await
        .unwrap();
}
#[tokio::test]
async fn connection_revision_and_approval_revision_are_atomic_guards() {
    let (store, mut connection, first) = fixture().await;
    let second = RouteConsentService::new();
    let a = first
        .review(store.native_catalog(), &connection.id, 1, &route(2), 0)
        .await
        .unwrap();
    let b = second
        .review(store.native_catalog(), &connection.id, 1, &route(2), 0)
        .await
        .unwrap();
    first
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &a.review_id,
            PlaintextConsent::BodyOnly,
            &route(2),
            1,
        )
        .await
        .unwrap();
    assert!(matches!(
        second
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &b.review_id,
                PlaintextConsent::BodyOnly,
                &route(2),
                1
            )
            .await,
        Err(Error::Conflict)
    ));
    let pending = first
        .review(store.native_catalog(), &connection.id, 1, &route(2), 2)
        .await
        .unwrap();
    connection.name = "edited".into();
    store.save_connection(connection.clone()).await.unwrap();
    assert!(matches!(
        first
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &pending.review_id,
                PlaintextConsent::BodyOnly,
                &route(2),
                3
            )
            .await,
        Err(Error::Conflict)
    ));
    assert!(matches!(
        store
            .native_catalog()
            .connection_route_approval(&connection.id, 2, 1, &route(2))
            .await,
        Err(Error::GateClosed)
    ));
}

#[tokio::test]
async fn bearer_http_requires_separate_key_consent_and_pending_reviews_are_ephemeral() {
    let (store, mut connection, service) = fixture().await;
    connection.auth_mode = "bearer".into();
    store.save_connection(connection.clone()).await.unwrap();
    let review = service
        .review(store.native_catalog(), &connection.id, 2, &route(2), 100)
        .await
        .unwrap();
    let command = uuid::Uuid::new_v4().to_string();
    assert!(matches!(
        service
            .approve_generation2(
                &store,
                &command,
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route(2),
                101
            )
            .await,
        Err(Error::ConnectionRouteBlocked)
    ));
    assert!(matches!(
        service
            .approve_generation2(
                &store,
                &command,
                &review.review_id,
                PlaintextConsent::DedicatedKeyAndBody,
                &route(2),
                99
            )
            .await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        RouteConsentService::new()
            .approve_generation2(
                &store,
                &command,
                &review.review_id,
                PlaintextConsent::DedicatedKeyAndBody,
                &route(2),
                102
            )
            .await,
        Err(Error::GateClosed)
    ));
    service
        .approve_generation2(
            &store,
            &command,
            &review.review_id,
            PlaintextConsent::DedicatedKeyAndBody,
            &route(2),
            103,
        )
        .await
        .unwrap();
    let network = RouteSnapshot::new(
        route(2).base_url(),
        route(2).addresses(),
        "different-network",
        Some(7),
    )
    .unwrap();
    assert!(matches!(
        store
            .native_catalog()
            .connection_route_approval(&connection.id, 2, 1, &network)
            .await,
        Err(Error::GateClosed)
    ));
    let interface = RouteSnapshot::new(
        route(2).base_url(),
        route(2).addresses(),
        "fixture-network",
        Some(8),
    )
    .unwrap();
    assert!(matches!(
        store
            .native_catalog()
            .connection_route_approval(&connection.id, 2, 1, &interface)
            .await,
        Err(Error::GateClosed)
    ));
    store
        .native_catalog()
        .connection_route_approval(&connection.id, 2, 1, &route(2))
        .await
        .unwrap()
        .revalidate(&route(2), AuthMode::Bearer, 1)
        .unwrap();
}

#[tokio::test]
async fn auth_change_blocks_old_approval_and_body_only_cannot_send_a_key() {
    let (store, mut connection, service) = fixture().await;
    let first = service
        .review(store.native_catalog(), &connection.id, 1, &route(2), 100)
        .await
        .unwrap();
    service
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &first.review_id,
            PlaintextConsent::BodyOnly,
            &route(2),
            101,
        )
        .await
        .unwrap();
    connection.auth_mode = "bearer".into();
    store.save_connection(connection.clone()).await.unwrap();
    assert!(matches!(
        store
            .native_catalog()
            .connection_route_approval(&connection.id, 2, 1, &route(2))
            .await,
        Err(Error::GateClosed)
    ));
    let review = service
        .review(store.native_catalog(), &connection.id, 2, &route(2), 102)
        .await
        .unwrap();
    assert!(matches!(
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route(2),
                103
            )
            .await,
        Err(Error::ConnectionRouteBlocked)
    ));
    let receipt = service
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::DedicatedKeyAndBody,
            &route(2),
            104,
        )
        .await
        .unwrap();
    assert_eq!(receipt.revision, 2);
    let approved = store
        .native_catalog()
        .connection_route_approval(&connection.id, 2, 2, &route(2))
        .await
        .unwrap();
    approved.revalidate(&route(2), AuthMode::Bearer, 2).unwrap();
    assert!(approved.revalidate(&route(2), AuthMode::None, 2).is_err());
}
