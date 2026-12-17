//! Remove the v52 additions before older-schema fixtures replay the migrations.
use sqlx::SqliteConnection;

pub async fn rewind_world_retirement(db: &mut SqliteConnection) {
    sqlx::raw_sql(include_str!("rewind_world_retirement.sql"))
        .execute(db)
        .await
        .unwrap();
}
