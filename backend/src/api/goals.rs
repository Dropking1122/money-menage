use axum::extract::{Path, State};
use axum::Json;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};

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
    check_member(&state.pool, user.family_id, input.owner_member_id).await?;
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

async fn check_member(pool: &sqlx::PgPool, family_id: Uuid, member_id: Option<Uuid>) -> AppResult<()> {
    if let Some(mid) = member_id {
        let ok: bool = sqlx::query_scalar(
            "select exists(select 1 from family_members where id = $1 and family_id = $2)",
        )
        .bind(mid)
        .bind(family_id)
        .fetch_one(pool)
        .await?;
        if !ok {
            return Err(AppError::BadRequest("member not found".into()));
        }
    }
    Ok(())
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
    if input.name.trim().is_empty() || input.target_amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("name and positive target_amount required".into()));
    }
    check_member(&state.pool, user.family_id, input.owner_member_id).await?;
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
    crate::activity::log(&state.pool, user.family_id, user.user_id, "goal.update", "savings_goal", Some(id), json!({})).await;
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
    if input.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    let date = crate::tz::today(&state.pool, user.family_id).await;
    let mut tx = state.pool.begin().await?;
    let goal: Option<(String, String)> = sqlx::query_as(
        "select status, name from savings_goals where id = $1 and family_id = $2 for update",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (goal_status, goal_name) = match goal {
        None => return Err(AppError::NotFound("goal not found".into())),
        Some((status, name)) if status == "active" => (status, name),
        Some(_) => return Err(AppError::Conflict("goal is not active".into())),
    };
    let _ = goal_status;
    // Lock dompet agar dua alokasi bersamaan tidak melewati saldo.
    let wallet_id: Option<Uuid> =
        sqlx::query_scalar("select id from wallets where id = $1 and family_id = $2 for update")
            .bind(input.wallet_id)
            .bind(user.family_id)
            .fetch_optional(&mut *tx)
            .await?;
    if wallet_id.is_none() {
        return Err(AppError::BadRequest("wallet not found".into()));
    }
    let free: Decimal = sqlx::query_scalar(
        "select coalesce(sum(e.debit - e.credit), 0)
         from ledger_entries e join ledger_accounts a on a.id = e.account_id
         where e.family_id = $1 and a.wallet_id = $2",
    )
    .bind(user.family_id)
    .bind(input.wallet_id)
    .fetch_one(&mut *tx)
    .await?;
    if input.amount > free {
        return Err(AppError::Conflict(format!(
            "allocation exceeds free balance ({free})"
        )));
    }
    let tx_id: Uuid = sqlx::query_scalar(
        "insert into transactions (family_id, wallet_id, created_by, transaction_type, amount,
            transaction_date, description, status)
         values ($1,$2,$3,'allocation',$4,$5,$6,'posted') returning id",
    )
    .bind(user.family_id)
    .bind(input.wallet_id)
    .bind(user.user_id)
    .bind(input.amount)
    .bind(date)
    .bind(format!("Alokasi ke {goal_name}"))
    .fetch_one(&mut *tx)
    .await?;
    let alloc_id: Uuid = sqlx::query_scalar(
        "insert into goal_allocations (family_id, goal_id, wallet_id, amount, transaction_id)
         values ($1,$2,$3,$4,$5) returning id",
    )
    .bind(user.family_id)
    .bind(id)
    .bind(input.wallet_id)
    .bind(input.amount)
    .bind(tx_id)
    .fetch_one(&mut *tx)
    .await?;
    crate::ledger::post_allocation(
        &mut tx,
        user.family_id,
        tx_id,
        input.wallet_id,
        id,
        &goal_name,
        input.amount,
        date,
    )
    .await?;
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "goal.allocate", "goal_allocation", Some(alloc_id), json!({"goal_id": id, "amount": input.amount.to_string(), "transaction_id": tx_id})).await;
    progress(State(state), user, Path(id)).await
}

pub async fn release(
    State(state): State<AppState>,
    user: AuthUser,
    Path((goal_id, alloc_id)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<Value>> {
    let date = crate::tz::today(&state.pool, user.family_id).await;
    let mut tx = state.pool.begin().await?;
    let alloc: Option<(Uuid, Decimal, Option<Uuid>)> = sqlx::query_as(
        "select wallet_id, amount, transaction_id from goal_allocations
         where id = $1 and goal_id = $2 and family_id = $3 and status = 'active' for update",
    )
    .bind(alloc_id)
    .bind(goal_id)
    .bind(user.family_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (wallet_id, amount, source_tx) = match alloc {
        Some(a) => a,
        None => return Err(AppError::NotFound("active allocation not found".into())),
    };
    let goal_name: String = sqlx::query_scalar(
        "select name from savings_goals where id = $1 and family_id = $2",
    )
    .bind(goal_id)
    .bind(user.family_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "update goal_allocations set status = 'released', released_at = now()
         where id = $1 and goal_id = $2 and family_id = $3 and status = 'active'",
    )
    .bind(alloc_id)
    .bind(goal_id)
    .bind(user.family_id)
    .execute(&mut *tx)
    .await?;
    if source_tx.is_some() {
        let tx_id: Uuid = sqlx::query_scalar(
            "insert into transactions (family_id, wallet_id, created_by, transaction_type, amount,
                transaction_date, description, status)
             values ($1,$2,$3,'allocation_release',$4,$5,$6,'posted') returning id",
        )
        .bind(user.family_id)
        .bind(wallet_id)
        .bind(user.user_id)
        .bind(amount)
        .bind(date)
        .bind(format!("Rilis alokasi {goal_name}"))
        .fetch_one(&mut *tx)
        .await?;
        crate::ledger::post_allocation_release(
            &mut tx,
            user.family_id,
            tx_id,
            wallet_id,
            goal_id,
            &goal_name,
            amount,
            date,
        )
        .await?;
    }
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "goal.release", "goal_allocation", Some(alloc_id), json!({"goal_id": goal_id})).await;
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