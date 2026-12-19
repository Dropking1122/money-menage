use axum::extract::{Path, Query, State};
use axum::Json;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};
use crate::ledger;

#[derive(Serialize, sqlx::FromRow)]
pub struct Wallet {
    pub id: Uuid,
    pub name: String,
    #[sqlx(rename = "type")]
    #[serde(rename = "type")]
    pub wallet_type: String,
    pub owner_member_id: Option<Uuid>,
    pub owner_name: Option<String>,
    pub currency: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub balance: Decimal,
    pub allocated: Decimal,
    pub free_balance: Decimal,
    pub created_at: DateTime<Utc>,
}

const WALLET_SELECT: &str = "select w.id, w.name, w.type, w.owner_member_id, m.name as owner_name, w.currency,
        w.description, w.is_active,
        coalesce((select sum(e.debit - e.credit) from ledger_entries e
                  join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0) as balance,
        coalesce((select sum(ga.amount) from goal_allocations ga
                  where ga.wallet_id = w.id and ga.status = 'active'), 0) as allocated,
        coalesce((select sum(e.debit - e.credit) from ledger_entries e
                  join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0) as free_balance,
        w.created_at
     from wallets w left join family_members m on m.id = w.owner_member_id";

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Wallet>>> {
    let include_archived = q.get("include_archived").map(|v| v == "1" || v == "true").unwrap_or(false);
    let sql = format!(
        "{WALLET_SELECT} where w.family_id = $1 and ($2 or w.is_active) order by w.is_active desc, w.name"
    );
    let rows = sqlx::query_as::<_, Wallet>(&sql)
        .bind(user.family_id)
        .bind(include_archived)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct WalletInput {
    pub name: String,
    #[serde(rename = "type")]
    pub wallet_type: String,
    pub owner_member_id: Option<Uuid>,
    pub description: Option<String>,
    pub opening_balance: Option<Decimal>,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<WalletInput>,
) -> AppResult<Json<Wallet>> {
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("name required".into()));
    }
    if !matches!(input.wallet_type.as_str(), "personal" | "shared") {
        return Err(AppError::BadRequest("type must be personal or shared".into()));
    }
    if input.wallet_type == "personal" && input.owner_member_id.is_none() {
        return Err(AppError::BadRequest("personal wallet requires owner_member_id".into()));
    }
    if input.wallet_type == "shared" && input.owner_member_id.is_some() {
        return Err(AppError::BadRequest("shared wallet cannot have an owner".into()));
    }
    let currency: String = sqlx::query_scalar("select currency from families where id = $1")
        .bind(user.family_id)
        .fetch_one(&state.pool)
        .await?;
    if let Some(mid) = input.owner_member_id {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from family_members where id = $1 and family_id = $2 and is_active)")
            .bind(mid).bind(user.family_id).fetch_one(&state.pool).await?;
        if !ok { return Err(AppError::BadRequest("owner not found".into())); }
    }

    let mut tx = state.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "insert into wallets (family_id, name, type, owner_member_id, currency, description)
         values ($1,$2,$3,$4,$5,$6) returning id",
    )
    .bind(user.family_id)
    .bind(input.name.trim())
    .bind(&input.wallet_type)
    .bind(input.owner_member_id)
    .bind(&currency)
    .bind(input.description)
    .fetch_one(&mut *tx)
    .await?;

    if let Some(opening) = input.opening_balance {
        if opening != Decimal::ZERO {
            let today = crate::tz::today(&state.pool, user.family_id).await;
            let tx_id: Uuid = sqlx::query_scalar(
                "insert into transactions (family_id, wallet_id, created_by, transaction_type, amount,
                    transaction_date, description, status)
                 values ($1,$2,$3,'adjustment',$4,$5,'Saldo awal','posted') returning id",
            )
            .bind(user.family_id)
            .bind(id)
            .bind(user.user_id)
            .bind(opening)
            .bind(today)
            .fetch_one(&mut *tx)
            .await?;
            ledger::post(
                &mut tx,
                user.family_id,
                tx_id,
                "adjustment",
                id,
                None,
                None,
                opening,
                today,
            )
            .await?;
        }
    }
    tx.commit().await?;

    let sql = format!("{WALLET_SELECT} where w.id = $1");
    let wallet = sqlx::query_as::<_, Wallet>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "wallet.create", "wallet", Some(id), json!({})).await;
    Ok(Json(wallet))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Wallet>> {
    let sql = format!("{WALLET_SELECT} where w.id = $1 and w.family_id = $2");
    let wallet = sqlx::query_as::<_, Wallet>(&sql)
        .bind(id)
        .bind(user.family_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("wallet not found".into()))?;
    Ok(Json(wallet))
}

#[derive(Deserialize)]
pub struct WalletUpdate {
    pub name: Option<String>,
    pub owner_member_id: Option<Uuid>,
    pub description: Option<String>,
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<WalletUpdate>,
) -> AppResult<Json<Wallet>> {
    let name = match input.name.as_deref().map(str::trim) {
        Some("") => return Err(AppError::BadRequest("name required".into())),
        Some(v) => Some(v),
        None => None,
    };
    if let Some(mid) = input.owner_member_id {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from family_members where id = $1 and family_id = $2 and is_active)")
            .bind(mid).bind(user.family_id).fetch_one(&state.pool).await?;
        if !ok { return Err(AppError::BadRequest("owner not found".into())); }
    }
    let res = sqlx::query(
        "update wallets set name = coalesce($1, name), owner_member_id = coalesce($2, owner_member_id),
            description = coalesce($3, description), updated_at = now()
         where id = $4 and family_id = $5",
    )
    .bind(name)
    .bind(input.owner_member_id)
    .bind(input.description)
    .bind(id)
    .bind(user.family_id)
    .execute(&state.pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("wallet not found".into()));
    }
    crate::activity::log(&state.pool, user.family_id, user.user_id, "wallet.update", "wallet", Some(id), json!({})).await;
    get(State(state), user, Path(id)).await
}

pub async fn archive(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<crate::api::members::ArchiveInput>,
) -> AppResult<Json<Wallet>> {
    sqlx::query("update wallets set is_active = $1, updated_at = now() where id = $2 and family_id = $3")
        .bind(input.active)
        .bind(id)
        .bind(user.family_id)
        .execute(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "wallet.archive", "wallet", Some(id), json!({"active": input.active})).await;
    get(State(state), user, Path(id)).await
}

pub async fn transactions(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let mut q2 = q;
    q2.insert("wallet_id".into(), id.to_string());
    crate::api::transactions::list(State(state), user, Query(q2)).await
}