use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};

#[derive(serde::Serialize, sqlx::FromRow)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Category>>> {
    let kind = q.get("kind").filter(|v| !v.is_empty()).cloned();
    let rows = sqlx::query_as::<_, Category>(
        "select id, name, kind, is_active from transaction_categories
         where family_id = $1 and ($2::text is null or kind = $2) order by kind, name",
    )
    .bind(user.family_id)
    .bind(kind)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct CategoryInput {
    pub name: String,
    pub kind: String,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<Category>> {
    if input.name.trim().is_empty() || !matches!(input.kind.as_str(), "income" | "expense") {
        return Err(AppError::BadRequest("name and kind (income|expense) required".into()));
    }
    let row = sqlx::query_as::<_, Category>(
        "insert into transaction_categories (family_id, name, kind) values ($1,$2,$3)
         returning id, name, kind, is_active",
    )
    .bind(user.family_id)
    .bind(input.name.trim())
    .bind(&input.kind)
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "category.create", "transaction_category", Some(row.id), json!({})).await;
    Ok(Json(row))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<Category>> {
    if input.name.trim().is_empty() || !matches!(input.kind.as_str(), "income" | "expense") {
        return Err(AppError::BadRequest("name and kind (income|expense) required".into()));
    }
    let row = sqlx::query_as::<_, Category>(
        "update transaction_categories set name = $1, kind = $2 where id = $3 and family_id = $4
         returning id, name, kind, is_active",
    )
    .bind(input.name.trim())
    .bind(&input.kind)
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("category not found".into()))?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "category.update", "transaction_category", Some(row.id), json!({})).await;
    Ok(Json(row))
}

pub async fn delete(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let used: bool = sqlx::query_scalar("select exists(select 1 from transactions where category_id = $1)")
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    if used {
        sqlx::query("update transaction_categories set is_active = false where id = $1 and family_id = $2")
            .bind(id)
            .bind(user.family_id)
            .execute(&state.pool)
            .await?;
        crate::activity::log(&state.pool, user.family_id, user.user_id, "category.archive", "transaction_category", Some(id), json!({})).await;
        return Ok(Json(json!({"archived": true})));
    }
    sqlx::query("delete from transaction_categories where id = $1 and family_id = $2")
        .bind(id)
        .bind(user.family_id)
        .execute(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "category.delete", "transaction_category", Some(id), json!({})).await;
    Ok(Json(json!({"deleted": true})))
}
