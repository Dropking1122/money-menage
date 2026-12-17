use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn log(
    pool: &PgPool,
    family_id: Uuid,
    user_id: Uuid,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    metadata: Value,
) {
    if let Err(e) = sqlx::query(
        "insert into activity_logs (family_id, user_id, action, entity_type, entity_id, metadata)
         values ($1,$2,$3,$4,$5,$6)",
    )
    .bind(family_id)
    .bind(user_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(metadata)
    .execute(pool)
    .await
    {
        tracing::warn!("activity log failed: {e}");
    }
}
