fn migration_selection(key: String, with_memory: bool) -> Selection {
    Selection {
        definitions: [key.clone()].into(),
        memory: if with_memory {
            [key].into()
        } else {
            Default::default()
        },
    }
}

async fn assert_no_migration_activity(store: &Generation2Store) {
    let rows: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM resource_dispatch_claims),
                (SELECT count(*) FROM resource_account_versions),
                (SELECT count(*) FROM memberships WHERE present=1),
                (SELECT count(*) FROM resident_placements)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(rows, (0, 0, 0, 0, 0));
}

async fn legacy_migration_receipt(store: &Generation2Store, resident_id: &str) -> String {
    sqlx::query_scalar(
        "SELECT json_array(id, source_store_id, package_id, payload_fingerprint, source_world_id,
                          source_place_id, source_resident_id, world_id, place_id, resident_id, prior_acceptance_id)
           FROM resident_transfer_acceptances WHERE resident_id=?",
    )
    .bind(resident_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap()
}
