use chrono::{NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

/// Timezone family (fallback UTC bila nilai tidak valid).
pub async fn family_tz(pool: &PgPool, family_id: Uuid) -> chrono_tz::Tz {
    sqlx::query_scalar::<_, String>("select timezone from families where id = $1")
        .bind(family_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .and_then(|s| s.parse().ok())
        .unwrap_or(chrono_tz::UTC)
}

/// Tanggal "hari ini" menurut timezone family.
pub async fn today(pool: &PgPool, family_id: Uuid) -> NaiveDate {
    Utc::now()
        .with_timezone(&family_tz(pool, family_id).await)
        .date_naive()
}
