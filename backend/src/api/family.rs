use axum::extract::{Multipart, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};

#[derive(serde::Serialize, sqlx::FromRow)]
pub struct Family {
    pub id: Uuid,
    pub name: String,
    pub currency: String,
    pub timezone: String,
    pub settings: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn get(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Family>> {
    let row = sqlx::query_as::<_, Family>(
        "select id, name, currency, timezone, settings, created_at from families where id = $1",
    )
    .bind(user.family_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(row))
}

#[derive(Deserialize)]
pub struct FamilyInput {
    pub name: Option<String>,
    pub currency: Option<String>,
    pub timezone: Option<String>,
    pub settings: Option<Value>,
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<FamilyInput>,
) -> AppResult<Json<Family>> {
    sqlx::query(
        "update families set name = coalesce($1, name), currency = coalesce($2, currency),
            timezone = coalesce($3, timezone), settings = coalesce($4, settings), updated_at = now()
         where id = $5",
    )
    .bind(input.name)
    .bind(input.currency)
    .bind(input.timezone)
    .bind(input.settings)
    .bind(user.family_id)
    .execute(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "family.update", "family", Some(user.family_id), json!({})).await;
    get(State(state), user).await
}

pub async fn settings(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let data: Value = sqlx::query_scalar("select data from settings where family_id = $1")
        .bind(user.family_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(data))
}

pub async fn update_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Json(data): Json<Value>,
) -> AppResult<Json<Value>> {
    sqlx::query(
        "insert into settings (family_id, data, updated_at) values ($1,$2,now())
         on conflict (family_id) do update set data = $2, updated_at = now()",
    )
    .bind(user.family_id)
    .bind(&data)
    .execute(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "settings.update", "settings", None, json!({})).await;
    Ok(Json(data))
}

pub async fn activity(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let limit = q.get("limit").and_then(|v| v.parse::<i64>().ok()).unwrap_or(100).clamp(1, 500);
    let rows: Vec<(Uuid, String, String, Option<Uuid>, DateTime<Utc>, Option<String>)> = sqlx::query_as(
        "select a.id, a.action, a.entity_type, a.entity_id, a.created_at, u.email
         from activity_logs a left join users u on u.id = a.user_id
         where a.family_id = $1 order by a.created_at desc limit $2",
    )
    .bind(user.family_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                json!({"id": r.0, "action": r.1, "entity_type": r.2, "entity_id": r.3, "created_at": r.4, "user": r.5})
            })
            .collect(),
    ))
}

// ---------- logo aplikasi ----------
// Disimpan sebagai satu file di {DATA_DIR}/uploads/logo.{png,jpg,webp}; hanya satu yang boleh ada
// supaya GET /logo tidak ambigu. Tidak lewat DB: satu keluarga, satu logo.

const LOGO_TYPES: [(&str, &str); 3] = [("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp")];

fn logo_path(state: &AppState, ext: &str) -> String {
    format!("{}/logo.{ext}", state.cfg.uploads())
}

pub async fn upload_logo(
    State(state): State<AppState>,
    user: AuthUser,
    mut multipart: Multipart,
) -> AppResult<Json<Value>> {
    let dir = state.cfg.uploads();
    tokio::fs::create_dir_all(&dir).await.map_err(|e| AppError::Internal(e.to_string()))?;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        let mime = field.content_type().unwrap_or("").to_string();
        let Some((_, ext)) = LOGO_TYPES.iter().find(|(m, _)| *m == mime) else {
            return Err(AppError::BadRequest("logo harus PNG, JPG, atau WEBP".into()));
        };
        let data = field.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
        if data.len() > 2 * 1024 * 1024 {
            return Err(AppError::BadRequest("logo maksimal 2MB".into()));
        }
        for (_, e) in LOGO_TYPES {
            let _ = tokio::fs::remove_file(logo_path(&state, e)).await;
        }
        tokio::fs::write(logo_path(&state, ext), &data)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        crate::activity::log(&state.pool, user.family_id, user.user_id, "family.logo", "family", Some(user.family_id), json!({})).await;
        return Ok(Json(json!({"ok": true, "ext": ext})));
    }
    Err(AppError::BadRequest("file logo tidak ditemukan".into()))
}

/// Publik: dipakai halaman login (belum ada sesi) dan PWA. Tanpa auth, isinya cuma gambar logo.
pub async fn logo(State(state): State<AppState>) -> Response {
    for (mime, ext) in LOGO_TYPES {
        if let Ok(bytes) = tokio::fs::read(logo_path(&state, ext)).await {
            return (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                bytes,
            )
                .into_response();
        }
    }
    // 404 jangan sampai di-cache browser: begitu logo diunggah, reload langsung memuatnya.
    (
        axum::http::StatusCode::NOT_FOUND,
        [(header::CACHE_CONTROL, "no-store")],
        "logo belum diatur",
    )
        .into_response()
}

pub async fn delete_logo(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    for (_, ext) in LOGO_TYPES {
        let _ = tokio::fs::remove_file(logo_path(&state, ext)).await;
    }
    crate::activity::log(&state.pool, user.family_id, user.user_id, "family.logo.reset", "family", Some(user.family_id), json!({})).await;
    Ok(Json(json!({"ok": true})))
}
