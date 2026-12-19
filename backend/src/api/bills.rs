use axum::extract::{Path, Query, State};
use axum::Json;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};
use crate::ledger;

#[derive(Serialize, sqlx::FromRow)]
pub struct Bill {
    pub id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub due_date: NaiveDate,
    pub status: String,
    pub wallet_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub notes: Option<String>,
    pub repeat_kind: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Bill>>> {
    let status = q.get("status").filter(|v| !v.is_empty()).cloned();
    let rows = sqlx::query_as::<_, Bill>(
        "select id, name, amount, due_date, status, wallet_id, category_id, notes, repeat_kind, created_at
         from bills where family_id = $1 and ($2::text is null or status = $2)
         order by due_date",
    )
    .bind(user.family_id)
    .bind(status)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct BillInput {
    pub name: String,
    pub amount: Decimal,
    pub due_date: NaiveDate,
    pub wallet_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub notes: Option<String>,
    /// "monthly" = setelah dibayar, tagihan bulan berikutnya dibuat otomatis.
    pub repeat_kind: Option<String>,
}

fn repeat_of(v: &Option<String>) -> AppResult<&str> {
    let k = v.as_deref().unwrap_or("once");
    if k == "once" || k == "monthly" {
        Ok(k)
    } else {
        Err(AppError::BadRequest("repeat_kind must be once or monthly".into()))
    }
}

async fn check_refs(
    pool: &sqlx::PgPool,
    family_id: Uuid,
    wallet_id: Option<Uuid>,
    category_id: Option<Uuid>,
) -> AppResult<()> {
    if let Some(wid) = wallet_id {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from wallets where id = $1 and family_id = $2 and is_active)")
            .bind(wid).bind(family_id).fetch_one(pool).await?;
        if !ok {
            return Err(AppError::BadRequest("wallet not found".into()));
        }
    }
    if let Some(cid) = category_id {
        let ok: bool = sqlx::query_scalar(
            "select exists(select 1 from transaction_categories where id = $1 and family_id = $2)",
        )
        .bind(cid).bind(family_id).fetch_one(pool).await?;
        if !ok {
            return Err(AppError::BadRequest("category not found".into()));
        }
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<BillInput>,
) -> AppResult<Json<Bill>> {
    if input.name.trim().is_empty() || input.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("name and positive amount required".into()));
    }
    check_refs(&state.pool, user.family_id, input.wallet_id, input.category_id).await?;
    let repeat = repeat_of(&input.repeat_kind)?;
    let row = sqlx::query_as::<_, Bill>(
        "insert into bills (family_id, name, amount, due_date, wallet_id, category_id, notes, repeat_kind)
         values ($1,$2,$3,$4,$5,$6,$7,$8)
         returning id, name, amount, due_date, status, wallet_id, category_id, notes, repeat_kind, created_at",
    )
    .bind(user.family_id)
    .bind(input.name.trim())
    .bind(input.amount)
    .bind(input.due_date)
    .bind(input.wallet_id)
    .bind(input.category_id)
    .bind(input.notes)
    .bind(repeat)
    .fetch_one(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "bill.create", "bill", Some(row.id), json!({})).await;
    Ok(Json(row))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<BillInput>,
) -> AppResult<Json<Value>> {
    if input.name.trim().is_empty() || input.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest("name and positive amount required".into()));
    }
    check_refs(&state.pool, user.family_id, input.wallet_id, input.category_id).await?;
    let repeat = repeat_of(&input.repeat_kind)?;
    let mut tx = state.pool.begin().await?;
    let row = sqlx::query_as::<_, Bill>(
        "update bills set name = $1, amount = $2, due_date = $3, wallet_id = $4, category_id = $5,
            notes = $6, repeat_kind = $7, updated_at = now(),
            reminded_at = case when due_date <> $3 then null else reminded_at end
         where id = $8 and family_id = $9
         returning id, name, amount, due_date, status, wallet_id, category_id, notes, repeat_kind, created_at",
    )
    .bind(input.name.trim())
    .bind(input.amount)
    .bind(input.due_date)
    .bind(input.wallet_id)
    .bind(input.category_id)
    .bind(input.notes)
    .bind(repeat)
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("bill not found".into()))?;
    // Tagihan yang sudah dibayar lalu diubah jadi bulanan: siapkan tagihan berikutnya
    // kalau belum ada tagihan belum-bayar dengan nama yang sama.
    let mut next_id: Option<Uuid> = None;
    if row.status == "paid" && row.repeat_kind == "monthly" {
        let pending: i64 = sqlx::query_scalar(
            "select count(*) from bills where family_id = $1 and name = $2 and status = 'unpaid'",
        )
        .bind(user.family_id)
        .bind(&row.name)
        .fetch_one(&mut *tx)
        .await?;
        if pending == 0 {
            let next_due = row
                .due_date
                .checked_add_months(chrono::Months::new(1))
                .unwrap_or(row.due_date + chrono::Duration::days(28));
            next_id = Some(
                sqlx::query_scalar(
                    "insert into bills (family_id, name, amount, due_date, wallet_id, category_id, notes, repeat_kind)
                     values ($1,$2,$3,$4,$5,$6,$7,'monthly') returning id",
                )
                .bind(user.family_id)
                .bind(&row.name)
                .bind(row.amount)
                .bind(next_due)
                .bind(row.wallet_id)
                .bind(row.category_id)
                .bind(&row.notes)
                .fetch_one(&mut *tx)
                .await?,
            );
        }
    }
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "bill.update", "bill", Some(row.id), json!({"next_bill_id": next_id})).await;
    let mut out = serde_json::to_value(&row).map_err(|e| AppError::Internal(e.to_string()))?;
    if let Some(obj) = out.as_object_mut() {
        obj.insert("next_bill_id".into(), json!(next_id));
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct PayInput {
    pub wallet_id: Uuid,
    pub paid_date: Option<NaiveDate>,
}

pub async fn pay(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<PayInput>,
) -> AppResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let bill = sqlx::query_as::<_, Bill>(
        "select id, name, amount, due_date, status, wallet_id, category_id, notes, repeat_kind, created_at
         from bills where id = $1 and family_id = $2 for update",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("bill not found".into()))?;
    if bill.status == "paid" {
        return Err(AppError::Conflict("bill already paid".into()));
    }
    let wallet_ok: bool = sqlx::query_scalar("select exists(select 1 from wallets where id = $1 and family_id = $2 and is_active)")
        .bind(input.wallet_id)
        .bind(user.family_id)
        .fetch_one(&mut *tx)
        .await?;
    if !wallet_ok {
        return Err(AppError::BadRequest("wallet not found".into()));
    }
    crate::ledger::check_free_balance(&mut tx, user.family_id, input.wallet_id, bill.amount).await?;
    let date = match input.paid_date {
        Some(d) => d,
        None => crate::tz::today(&state.pool, user.family_id).await,
    };
    let tx_id: Uuid = sqlx::query_scalar(
        "insert into transactions (family_id, wallet_id, category_id, created_by, transaction_type, amount,
            transaction_date, description, status)
         values ($1,$2,$3,$4,'expense',$5,$6,$7,'posted') returning id",
    )
    .bind(user.family_id)
    .bind(input.wallet_id)
    .bind(bill.category_id)
    .bind(user.user_id)
    .bind(bill.amount)
    .bind(date)
    .bind(format!("Pembayaran tagihan: {}", bill.name))
    .fetch_one(&mut *tx)
    .await?;
    ledger::post(
        &mut tx,
        user.family_id,
        tx_id,
        "expense",
        input.wallet_id,
        None,
        bill.category_id,
        bill.amount,
        date,
    )
    .await?;
    sqlx::query("insert into bill_payments (bill_id, amount, transaction_id) values ($1,$2,$3) on conflict (bill_id) do nothing")
        .bind(id)
        .bind(bill.amount)
        .bind(tx_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update bills set status = 'paid', updated_at = now() where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // Bulanan: siapkan tagihan periode berikutnya (tanggal sama bulan depan, di-clamp ke akhir bulan).
    let mut next_id: Option<Uuid> = None;
    if bill.repeat_kind == "monthly" {
        let next_due = bill
            .due_date
            .checked_add_months(chrono::Months::new(1))
            .unwrap_or(bill.due_date + chrono::Duration::days(28));
        next_id = Some(
            sqlx::query_scalar(
                "insert into bills (family_id, name, amount, due_date, wallet_id, category_id, notes, repeat_kind)
                 values ($1,$2,$3,$4,$5,$6,$7,'monthly') returning id",
            )
            .bind(user.family_id)
            .bind(&bill.name)
            .bind(bill.amount)
            .bind(next_due)
            .bind(bill.wallet_id)
            .bind(bill.category_id)
            .bind(&bill.notes)
            .fetch_one(&mut *tx)
            .await?,
        );
    }
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "bill.pay", "bill", Some(id), json!({"transaction_id": tx_id})).await;
    Ok(Json(json!({"ok": true, "transaction_id": tx_id, "next_bill_id": next_id})))
}

pub async fn delete(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let paid: Option<String> = sqlx::query_scalar("select status from bills where id = $1 and family_id = $2")
        .bind(id)
        .bind(user.family_id)
        .fetch_optional(&state.pool)
        .await?;
    match paid.as_deref() {
        None => return Err(AppError::NotFound("bill not found".into())),
        Some("paid") => {
            return Err(AppError::Conflict("paid bill cannot be deleted".into()));
        }
        _ => {}
    }
    sqlx::query("delete from bills where id = $1 and family_id = $2")
        .bind(id)
        .bind(user.family_id)
        .execute(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "bill.delete", "bill", Some(id), json!({})).await;
    Ok(Json(json!({"ok": true})))
}
