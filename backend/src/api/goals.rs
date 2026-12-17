use axum::extract::{Path, State};
use axum::Json;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};
use crate::ledger;

#[derive(Serialize, sqlx::FromRow)]
pub struct Goal {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub target_amount: Decimal,
    pub target_date: Option<NaiveDate>,
    pub owner_member_id: Option<Uuid>,
    pub owner_name: Option<String>,
    pub goal_type: String,
    pub status: String,
    pub allocated: Decimal,
    pub created_at: DateTime<Utc>,
}

const SELECT: &str = "select g.id, g.name, g.description, g.target_amount, g.target_date, g.owner_member_id,
        m.name as owner_name, g.goal_type, g.status,
        coalesce((select sum(a.amount) from goal_allocations a where a.goal_id = g.id and a.status = 'active'), 0) as allocated,
        g.created_at
    from savings_goals g left join family_members m on m.id = g.owner_member_id";

pub async fn list(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<Goal>>> {
    let sql = format!("{SELECT} where g.family_id = $1 order by g.status, g.created_at desc");
    let rows = sqlx::query_as::<_, Goal>(&sql)
        .bind(user.family_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct GoalInput {
    pub name: String,
    pub description: Option<String>,
    pub target_amount: Decimal,
    pub target_date: Option<NaiveDate>,
    pub owner_member_id: Option<Uuid>,
    pub goal_type: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<GoalInput>,
) -> AppResult<Json<Goal>> {
    if input.name.trim().is_empty() || input.target_amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("name and positive target_amount required".into()));
    }
    let id: Uuid = sqlx::query_scalar(
        "insert into savings_goals (family_id, name, description, target_amount, target_date, owner_member_id, goal_type)
         values ($1,$2,$3,$4,$5,$6,$7) returning id",
    )
    .bind(user.family_id)
    .bind(input.name.trim())
    .bind(input.description)
    .bind(input.target_amount)
    .bind(input.target_date)
    .bind(input.owner_member_id)
    .bind(input.goal_type.unwrap_or_else(|| "purchase".into()))
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "goal.create", "savings_goal", Some(id), json!({})).await;
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

async fn fetch(pool: &sqlx::PgPool, family_id: Uuid, id: Uuid) -> AppResult<Goal> {
    let sql = format!("{SELECT} where g.id = $1 and g.family_id = $2");
    sqlx::query_as::<_, Goal>(&sql)
        .bind(id)
        .bind(family_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("goal not found".into()))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Goal>> {
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<GoalInput>,
) -> AppResult<Json<Goal>> {
    fetch(&state.pool, user.family_id, id).await?;
    sqlx::query(
        "update savings_goals set name = $1, description = $2, target_amount = $3, target_date = $4,
            owner_member_id = $5, goal_type = coalesce($6, goal_type),
            status = coalesce($9, status), updated_at = now()
         where id = $7 and family_id = $8",
    )
    .bind(input.name.trim())
    .bind(input.description)
    .bind(input.target_amount)
    .bind(input.target_date)
    .bind(input.owner_member_id)
    .bind(input.goal_type)
    .bind(id)
    .bind(user.family_id)
    .bind(input.status)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

#[derive(Deserialize)]
pub struct AllocInput {
    pub wallet_id: Uuid,
    pub amount: Decimal,
}

pub async fn allocate(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<AllocInput>,
) -> AppResult<Json<Value>> {
    let goal = fetch(&state.pool, user.family_id, id).await?;
    if goal.status != "active" {
        return Err(AppError::Conflict("goal is not active".into()));
    }
    if input.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    let free = ledger::free_balance(&state.pool, user.family_id, input.wallet_id).await?;
    if input.amount > free {
        return Err(AppError::Conflict(format!(
            "allocation exceeds free balance ({free})"
        )));
    }
    let alloc_id: Uuid = sqlx::query_scalar(
        "insert into goal_allocations (family_id, goal_id, wallet_id, amount) values ($1,$2,$3,$4) returning id",
    )
    .bind(user.family_id)
    .bind(id)
    .bind(input.wallet_id)
    .bind(input.amount)
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "goal.allocate", "goal_allocation", Some(alloc_id), json!({"goal_id": id, "amount": input.amount.to_string()})).await;
    progress(State(state), user, Path(id)).await
}

pub async fn release(
    State(state): State<AppState>,
    user: AuthUser,
    Path((goal_id, alloc_id)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<Value>> {
    let affected = sqlx::query(
        "update goal_allocations set status = 'released', released_at = now()
         where id = $1 and goal_id = $2 and family_id = $3 and status = 'active'",
    )
    .bind(alloc_id)
    .bind(goal_id)
    .bind(user.family_id)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("active allocation not found".into()));
    }
    crate::activity::log(&state.pool, user.family_id, user.user_id, "goal.release", "goal_allocation", Some(alloc_id), json!({})).await;
    progress(State(state), user, Path(goal_id)).await
}

pub async fn progress(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let goal = fetch(&state.pool, user.family_id, id).await?;
    let allocations: Vec<(Uuid, Uuid, Decimal, String, String, DateTime<Utc>)> = sqlx::query_as(
        "select a.id, a.wallet_id, a.amount, a.status, w.name, a.created_at
         from goal_allocations a join wallets w on w.id = a.wallet_id
         where a.goal_id = $1 order by a.created_at desc",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let percent = if goal.target_amount > Decimal::ZERO {
        (goal.allocated / goal.target_amount * Decimal::from(100)).min(Decimal::from(100))
    } else {
        Decimal::ZERO
    };
    Ok(Json(json!({
        "goal": goal,
        "allocated": goal.allocated,
        "percent": percent.round_dp(2),
        "allocations": allocations.into_iter().map(|a| json!({
            "id": a.0, "wallet_id": a.1, "amount": a.2, "status": a.3, "wallet_name": a.4, "created_at": a.5
        })).collect::<Vec<_>>()
    })))
}
