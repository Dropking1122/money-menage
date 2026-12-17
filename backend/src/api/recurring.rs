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
pub struct Recurring {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub transfer_wallet_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub member_id: Option<Uuid>,
    pub transaction_type: String,
    pub amount: Decimal,
    pub description: Option<String>,
    pub frequency: String,
    pub interval_count: i32,
    pub next_run_date: NaiveDate,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

const SELECT: &str = "select id, wallet_id, transfer_wallet_id, category_id, member_id, transaction_type,
    amount, description, frequency, interval_count, next_run_date, is_active, created_at
    from recurring_transactions";

pub async fn list(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<Recurring>>> {
    let rows = sqlx::query_as::<_, Recurring>(&format!(
        "{SELECT} where family_id = $1 order by is_active desc, next_run_date"
    ))
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct RecurringInput {
    pub wallet_id: Uuid,
    pub transfer_wallet_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub member_id: Option<Uuid>,
    pub transaction_type: String,
    pub amount: Decimal,
    pub description: Option<String>,
    pub frequency: String,
    pub interval_count: Option<i32>,
    pub next_run_date: NaiveDate,
    pub is_active: Option<bool>,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<RecurringInput>,
) -> AppResult<Json<Recurring>> {
    if !matches!(input.transaction_type.as_str(), "income" | "expense" | "transfer") {
        return Err(AppError::BadRequest("invalid transaction_type".into()));
    }
    if !matches!(input.frequency.as_str(), "daily" | "weekly" | "monthly" | "yearly" | "custom") {
        return Err(AppError::BadRequest("invalid frequency".into()));
    }
    if input.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    if input.transaction_type == "transfer" && input.transfer_wallet_id.is_none() {
        return Err(AppError::BadRequest("transfer_wallet_id required".into()));
    }
    let row = sqlx::query_as::<_, Recurring>(
        "insert into recurring_transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id,
            transaction_type, amount, description, frequency, interval_count, next_run_date, is_active)
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
         returning id, wallet_id, transfer_wallet_id, category_id, member_id, transaction_type, amount,
            description, frequency, interval_count, next_run_date, is_active, created_at",
    )
    .bind(user.family_id)
    .bind(input.wallet_id)
    .bind(input.transfer_wallet_id)
    .bind(input.category_id)
    .bind(input.member_id)
    .bind(&input.transaction_type)
    .bind(input.amount)
    .bind(input.description)
    .bind(&input.frequency)
    .bind(input.interval_count.unwrap_or(1))
    .bind(input.next_run_date)
    .bind(input.is_active.unwrap_or(true))
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(row))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<RecurringInput>,
) -> AppResult<Json<Recurring>> {
    let row = sqlx::query_as::<_, Recurring>(
        "update recurring_transactions set wallet_id = $1, transfer_wallet_id = $2, category_id = $3,
            member_id = $4, transaction_type = $5, amount = $6, description = $7, frequency = $8,
            interval_count = $9, next_run_date = $10, is_active = coalesce($11, is_active), updated_at = now()
         where id = $12 and family_id = $13
         returning id, wallet_id, transfer_wallet_id, category_id, member_id, transaction_type, amount,
            description, frequency, interval_count, next_run_date, is_active, created_at",
    )
    .bind(input.wallet_id)
    .bind(input.transfer_wallet_id)
    .bind(input.category_id)
    .bind(input.member_id)
    .bind(&input.transaction_type)
    .bind(input.amount)
    .bind(input.description)
    .bind(&input.frequency)
    .bind(input.interval_count.unwrap_or(1))
    .bind(input.next_run_date)
    .bind(input.is_active)
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("recurring transaction not found".into()))?;
    Ok(Json(row))
}

use chrono::Datelike;

fn advance(date: NaiveDate, frequency: &str, interval: i32) -> NaiveDate {
    let interval = interval.max(1);
    match frequency {
        "daily" => date + chrono::Duration::days(interval as i64),
        "weekly" => date + chrono::Duration::weeks(interval as i64),
        "monthly" => {
            let mut y = date.year();
            let mut m = date.month() as i32 + interval;
            while m > 12 {
                m -= 12;
                y += 1;
            }
            let day = date.day().min(28);
            NaiveDate::from_ymd_opt(y, m as u32, day).unwrap_or(date)
        }
        "yearly" => NaiveDate::from_ymd_opt(date.year() + interval, date.month(), date.day().min(28))
            .unwrap_or(date),
        _ => date + chrono::Duration::days(interval as i64),
    }
}

/// Scheduler tick: materializes due recurring transactions exactly once per run date.
pub async fn run_due(pool: &sqlx::PgPool) -> AppResult<u32> {
    use chrono::Datelike;
    let today = Utc::now().date_naive();
    let due = sqlx::query_as::<_, Recurring>(&format!(
        "{SELECT} where is_active and next_run_date <= $1 order by next_run_date limit 50"
    ))
    .bind(today)
    .fetch_all(pool)
    .await?;

    let mut created = 0u32;
    for rec in due {
        let mut tx = pool.begin().await?;
        let claim: Option<Uuid> = sqlx::query_scalar(
            "insert into recurring_executions (recurring_id, run_date) values ($1,$2)
             on conflict (recurring_id, run_date) do nothing returning id",
        )
        .bind(rec.id)
        .bind(rec.next_run_date)
        .fetch_optional(&mut *tx)
        .await?;
        if claim.is_none() {
            tx.rollback().await.ok();
            continue;
        }
        let owner: Uuid = sqlx::query_scalar("select id from users order by created_at limit 1")
            .fetch_one(&mut *tx)
            .await?;

        let tx_id: Uuid = sqlx::query_scalar(
            "insert into transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id, created_by,
                transaction_type, amount, transaction_date, description, status, idempotency_key)
             values ((select family_id from recurring_transactions where id = $1), $2,$3,$4,$5,$6,$7,$8,$9,$10,'posted',$11)
             returning id",
        )
        .bind(rec.id)
        .bind(rec.wallet_id)
        .bind(rec.transfer_wallet_id)
        .bind(rec.category_id)
        .bind(rec.member_id)
        .bind(owner)
        .bind(&rec.transaction_type)
        .bind(rec.amount)
        .bind(rec.next_run_date)
        .bind(rec.description.clone().or_else(|| Some("Transaksi berulang".into())))
        .bind(format!("rec:{}:{}", rec.id, rec.next_run_date))
        .fetch_one(&mut *tx)
        .await?;

        let family_id: Uuid = sqlx::query_scalar("select family_id from recurring_transactions where id = $1")
            .bind(rec.id)
            .fetch_one(&mut *tx)
            .await?;
        ledger::post(
            &mut tx,
            family_id,
            tx_id,
            &rec.transaction_type,
            rec.wallet_id,
            rec.transfer_wallet_id,
            rec.category_id,
            rec.amount,
            rec.next_run_date,
        )
        .await?;
        sqlx::query("update recurring_executions set transaction_id = $1 where recurring_id = $2 and run_date = $3")
            .bind(tx_id)
            .bind(rec.id)
            .bind(rec.next_run_date)
            .execute(&mut *tx)
            .await?;
        sqlx::query("update recurring_transactions set next_run_date = $1, updated_at = now() where id = $2")
            .bind(advance(rec.next_run_date, &rec.frequency, rec.interval_count))
            .bind(rec.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        created += 1;
    }
    Ok(created)
}

pub async fn run_now(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Value>> {
    let n = run_due(&state.pool).await?;
    Ok(Json(json!({"created": n})))
}
