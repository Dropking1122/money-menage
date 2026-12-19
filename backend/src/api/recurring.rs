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
    pub anchor_day: Option<i32>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

const SELECT: &str = "select id, wallet_id, transfer_wallet_id, category_id, member_id, transaction_type,
    amount, description, frequency, interval_count, next_run_date, anchor_day, is_active, created_at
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

async fn validate(pool: &sqlx::PgPool, family_id: Uuid, input: &RecurringInput) -> AppResult<()> {
    if !matches!(input.transaction_type.as_str(), "income" | "expense" | "transfer") {
        return Err(AppError::BadRequest("invalid transaction_type".into()));
    }
    if !matches!(input.frequency.as_str(), "daily" | "weekly" | "monthly" | "yearly" | "custom") {
        return Err(AppError::BadRequest("invalid frequency".into()));
    }
    if input.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    if input.interval_count.unwrap_or(1) < 1 {
        return Err(AppError::BadRequest("interval_count must be >= 1".into()));
    }
    if input.transaction_type == "transfer" && input.transfer_wallet_id.is_none() {
        return Err(AppError::BadRequest("transfer_wallet_id required".into()));
    }
    for wallet in [Some(input.wallet_id), input.transfer_wallet_id].into_iter().flatten() {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from wallets where id = $1 and family_id = $2 and is_active)")
            .bind(wallet).bind(family_id).fetch_one(pool).await?;
        if !ok {
            return Err(AppError::BadRequest("wallet not found".into()));
        }
    }
    if let Some(cid) = input.category_id {
        let ok: bool = sqlx::query_scalar(
            "select exists(select 1 from transaction_categories where id = $1 and family_id = $2 and is_active)",
        )
        .bind(cid).bind(family_id).fetch_one(pool).await?;
        if !ok {
            return Err(AppError::BadRequest("category not found".into()));
        }
    }
    if let Some(mid) = input.member_id {
        let ok: bool = sqlx::query_scalar(
            "select exists(select 1 from family_members where id = $1 and family_id = $2)",
        )
        .bind(mid).bind(family_id).fetch_one(pool).await?;
        if !ok {
            return Err(AppError::BadRequest("member not found".into()));
        }
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<RecurringInput>,
) -> AppResult<Json<Recurring>> {
    validate(&state.pool, user.family_id, &input).await?;
    let row = sqlx::query_as::<_, Recurring>(
        "insert into recurring_transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id,
            transaction_type, amount, description, frequency, interval_count, next_run_date, anchor_day, is_active)
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
         returning id, wallet_id, transfer_wallet_id, category_id, member_id, transaction_type, amount,
            description, frequency, interval_count, next_run_date, anchor_day, is_active, created_at",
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
    .bind(input.next_run_date.day() as i32)
    .bind(input.is_active.unwrap_or(true))
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "recurring.create", "recurring_transaction", Some(row.id), json!({})).await;
    Ok(Json(row))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<RecurringInput>,
) -> AppResult<Json<Recurring>> {
    validate(&state.pool, user.family_id, &input).await?;
    let row = sqlx::query_as::<_, Recurring>(
        "update recurring_transactions set wallet_id = $1, transfer_wallet_id = $2, category_id = $3,
            member_id = $4, transaction_type = $5, amount = $6, description = $7, frequency = $8,
            interval_count = $9, next_run_date = $10, anchor_day = $11, is_active = coalesce($12, is_active), updated_at = now()
         where id = $13 and family_id = $14
         returning id, wallet_id, transfer_wallet_id, category_id, member_id, transaction_type, amount,
            description, frequency, interval_count, next_run_date, anchor_day, is_active, created_at",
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
    .bind(input.next_run_date.day() as i32)
    .bind(input.is_active)
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("recurring transaction not found".into()))?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "recurring.update", "recurring_transaction", Some(row.id), json!({})).await;
    Ok(Json(row))
}

use chrono::Datelike;

fn last_day(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

/// Hitung jadwal berikutnya. `anchor` adalah tanggal asli (mis. 31) agar bulan pendek
/// tidak menggeser jadwal berikutnya secara permanen ke tanggal 28.
fn advance(date: NaiveDate, frequency: &str, interval: i32, anchor: u32) -> NaiveDate {
    let interval = interval.max(1);
    match frequency {
        "daily" => date + chrono::Duration::days(interval as i64),
        "weekly" => date + chrono::Duration::weeks(interval as i64),
        "monthly" | "yearly" => {
            let months = if frequency == "monthly" { interval } else { interval * 12 };
            let total = date.year() * 12 + (date.month() as i32 - 1) + months;
            let y = total.div_euclid(12);
            let m = total.rem_euclid(12) as u32 + 1;
            let day = anchor.clamp(1, last_day(y, m));
            NaiveDate::from_ymd_opt(y, m, day).unwrap_or(date)
        }
        // custom: setiap `interval` hari
        _ => date + chrono::Duration::days(interval as i64),
    }
}

/// Scheduler tick: materializes due recurring transactions exactly once per run date.
pub async fn run_due(pool: &sqlx::PgPool, family_id: Option<Uuid>) -> AppResult<u32> {
    let families: Vec<Uuid> = match family_id {
        Some(f) => vec![f],
        None => sqlx::query_scalar("select id from families").fetch_all(pool).await?,
    };
    let mut created = 0u32;
    for fam in families {
        let today = crate::tz::today(pool, fam).await;
        let due = sqlx::query_as::<_, Recurring>(&format!(
            "{SELECT} where is_active and family_id = $2 and next_run_date <= $1
             order by next_run_date limit 50"
        ))
        .bind(today)
        .bind(fam)
        .fetch_all(pool)
        .await?;
        for rec in due {
            match run_one(pool, &rec).await {
                Ok(true) => created += 1,
                Ok(false) => {}
                Err(e) => eprintln!("recurring {} failed: {e:?}", rec.id),
            }
        }
    }
    Ok(created)
}

async fn run_one(pool: &sqlx::PgPool, rec: &Recurring) -> AppResult<bool> {
    {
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
            return Ok(false);
        }
        let rec_family: Uuid = sqlx::query_scalar("select family_id from recurring_transactions where id = $1")
            .bind(rec.id)
            .fetch_one(&mut *tx)
            .await?;
        let owner: Uuid = sqlx::query_scalar(
            "select coalesce(
                (select user_id from sessions where family_id = $1 order by created_at desc limit 1),
                (select id from users order by created_at limit 1))",
        )
        .bind(rec_family)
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
        // Jangan pernah auto-post pengeluaran yang membuat saldo minus: lewati dulu, coba lagi tick berikutnya.
        if rec.transaction_type == "expense" {
            if let Err(e) = ledger::check_free_balance(&mut tx, family_id, rec.wallet_id, rec.amount).await {
                tx.rollback().await.ok();
                tracing::warn!("recurring {} skipped: {:?}", rec.id, e);
                return Ok(false);
            }
        }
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
            .bind(advance(rec.next_run_date, &rec.frequency, rec.interval_count, rec.anchor_day.map(|d| d as u32).unwrap_or(rec.next_run_date.day())))
            .bind(rec.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }
}

pub async fn run_now(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let n = run_due(&state.pool, Some(user.family_id)).await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "recurring.run_now", "recurring", None, json!({"created": n})).await;
    Ok(Json(json!({"created": n})))
}

#[cfg(test)]
mod tests {
    use super::advance;
    use chrono::NaiveDate;

    #[test]
    fn monthly_anchor_keeps_last_day() {
        let jan31 = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let feb = advance(jan31, "monthly", 1, 31);
        assert_eq!(feb, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        let mar = advance(feb, "monthly", 1, 31);
        assert_eq!(mar, NaiveDate::from_ymd_opt(2026, 3, 31).unwrap());
        let apr = advance(mar, "monthly", 1, 31);
        assert_eq!(apr, NaiveDate::from_ymd_opt(2026, 4, 30).unwrap());
    }

    #[test]
    fn yearly_anchor_and_leap() {
        let d = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        let next = advance(d, "yearly", 1, 29);
        assert_eq!(next, NaiveDate::from_ymd_opt(2025, 2, 28).unwrap());
        let back = advance(next, "yearly", 1, 29);
        assert_eq!(back, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }

    #[test]
    fn custom_and_weekly() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(advance(d, "custom", 3, 17), NaiveDate::from_ymd_opt(2026, 12, 20).unwrap());
        assert_eq!(advance(d, "weekly", 2, 17), NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
        assert_eq!(advance(d, "daily", 5, 17), NaiveDate::from_ymd_opt(2026, 12, 22).unwrap());
    }
}
