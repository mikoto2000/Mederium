//! Remove v52 and dependent v53 objects before replaying migrations.
use sqlx::SqliteConnection;

pub async fn rewind_world_retirement(db: &mut SqliteConnection) {
    sqlx::raw_sql(include_str!("rewind_world_retirement.sql"))
        .execute(db)
        .await
        .unwrap();
}
