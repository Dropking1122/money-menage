use axum::extract::{Path, State};
use axum::Json;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};

#[derive(Serialize, sqlx::FromRow)]
pub struct Member {
    pub id: Uuid,
    pub name: String,
    pub relationship: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub avatar_path: Option<String>,
    pub notes: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> AppResult<Json<Vec<Member>>> {
    let include_archived = q.get("include_archived").map(|v| v == "1" || v == "true").unwrap_or(false);
    let rows = sqlx::query_as::<_, Member>(
        "select id, name, relationship, birth_date, avatar_path, notes, is_active, created_at
         from family_members where family_id = $1 and ($2 or is_active)
         order by is_active desc, created_at",
    )
    .bind(user.family_id)
    .bind(include_archived)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct MemberInput {
    pub name: String,
    pub relationship: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub avatar_path: Option<String>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<MemberInput>,
) -> AppResult<Json<Member>> {
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("name required".into()));
    }
    let row = sqlx::query_as::<_, Member>(
        "insert into family_members (family_id, name, relationship, birth_date, avatar_path, notes, is_active)
         values ($1,$2,$3,$4,$5,$6,$7)
         returning id, name, relationship, birth_date, avatar_path, notes, is_active, created_at",
    )
    .bind(user.family_id)
    .bind(input.name.trim())
    .bind(input.relationship)
    .bind(input.birth_date)
    .bind(input.avatar_path)
    .bind(input.notes)
    .bind(input.is_active.unwrap_or(true))
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "member.create", "family_member", Some(row.id), json!({})).await;
    Ok(Json(row))
}

async fn fetch(pool: &sqlx::PgPool, family_id: Uuid, id: Uuid) -> AppResult<Member> {
    sqlx::query_as::<_, Member>(
        "select id, name, relationship, birth_date, avatar_path, notes, is_active, created_at
         from family_members where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(family_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("member not found".into()))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Member>> {
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<MemberInput>,
) -> AppResult<Json<Member>> {
    fetch(&state.pool, user.family_id, id).await?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("name required".into()));
    }
    let row = sqlx::query_as::<_, Member>(
        "update family_members set name = $1, relationship = $2, birth_date = $3, avatar_path = $4,
            notes = $5, is_active = coalesce($6, is_active), updated_at = now()
         where id = $7 and family_id = $8
         returning id, name, relationship, birth_date, avatar_path, notes, is_active, created_at",
    )
    .bind(input.name.trim())
    .bind(input.relationship)
    .bind(input.birth_date)
    .bind(input.avatar_path)
    .bind(input.notes)
    .bind(input.is_active)
    .bind(id)
    .bind(user.family_id)
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "member.update", "family_member", Some(id), json!({})).await;
    Ok(Json(row))
}

#[derive(Deserialize)]
pub struct ArchiveInput {
    pub active: bool,
}

pub async fn archive(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<ArchiveInput>,
) -> AppResult<Json<Member>> {
    let row = sqlx::query_as::<_, Member>(
        "update family_members set is_active = $1, updated_at = now()
         where id = $2 and family_id = $3
         returning id, name, relationship, birth_date, avatar_path, notes, is_active, created_at",
    )
    .bind(input.active)
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("member not found".into()))?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "member.archive", "family_member", Some(id), json!({"active": input.active})).await;
    Ok(Json(row))
}

pub async fn delete(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let used: bool = sqlx::query_scalar(
        "select exists(select 1 from transactions where member_id = $1)
             or exists(select 1 from wallets where owner_member_id = $1)
             or exists(select 1 from savings_goals where owner_member_id = $1)",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    if used {
        return Err(AppError::Conflict(
            "member is referenced by financial data; archive it instead".into(),
        ));
    }
    let affected = sqlx::query("delete from family_members where id = $1 and family_id = $2")
        .bind(id)
        .bind(user.family_id)
        .execute(&state.pool)
        .await?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("member not found".into()));
    }
    crate::activity::log(&state.pool, user.family_id, user.user_id, "member.delete", "family_member", Some(id), json!({})).await;
    Ok(Json(json!({"ok": true})))
}

