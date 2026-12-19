use axum::extract::{Multipart, Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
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
pub struct TxRow {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub transfer_wallet_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub member_id: Option<Uuid>,
    pub transaction_type: String,
    pub amount: Decimal,
    pub transaction_date: NaiveDate,
    pub description: Option<String>,
    pub reference_number: Option<String>,
    pub status: String,
    pub reversal_of: Option<Uuid>,
    pub wallet_name: Option<String>,
    pub category_name: Option<String>,
    pub member_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub attachments: Value,
}

const SELECT: &str = "select t.id, t.wallet_id, t.transfer_wallet_id, t.category_id, t.member_id,
        t.transaction_type, t.amount, t.transaction_date, t.description, t.reference_number, t.status,
        t.reversal_of, w.name as wallet_name, c.name as category_name, m.name as member_name, t.created_at,
        coalesce((select json_agg(json_build_object('id', a.id, 'name', a.original_name, 'mime', a.mime, 'size', a.size_bytes) order by a.created_at)
                  from attachments a where a.transaction_id = t.id), '[]'::json) as attachments
    from transactions t
    left join wallets w on w.id = t.wallet_id
    left join transaction_categories c on c.id = t.category_id
    left join family_members m on m.id = t.member_id";

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let parse_uuid = |key: &str| q.get(key).filter(|v| !v.is_empty()).and_then(|v| Uuid::parse_str(v).ok());
    let parse_date = |key: &str| {
        q.get(key)
            .filter(|v| !v.is_empty())
            .and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok())
    };
    let page = q.get("page").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1).max(1);
    let per_page = q.get("per_page").and_then(|v| v.parse::<i64>().ok()).unwrap_or(50).clamp(1, 500);
    let wallet_id = parse_uuid("wallet_id");
    let member_id = parse_uuid("member_id");
    let category_id = parse_uuid("category_id");
    let kind = q.get("type").filter(|v| !v.is_empty()).cloned();
    let status = q.get("status").filter(|v| !v.is_empty()).cloned();
    let search = q.get("q").filter(|v| !v.is_empty()).map(|v| format!("%{v}%"));

    let filter = "where t.family_id = $1
          and ($2::date is null or t.transaction_date >= $2)
          and ($3::date is null or t.transaction_date <= $3)
          and ($4::uuid is null or t.wallet_id = $4 or t.transfer_wallet_id = $4)
          and ($5::uuid is null or coalesce(t.member_id, w.owner_member_id) = $5)
          and ($6::uuid is null or t.category_id = $6)
          and ($7::text is null or t.transaction_type = $7)
          and ($8::text is null or t.status = $8)
          and ($9::text is null or t.description ilike $9 or t.reference_number ilike $9)";

    let total: i64 = sqlx::query_scalar(&format!(
        "select count(*) from transactions t left join wallets w on w.id = t.wallet_id {filter}"
    ))
        .bind(user.family_id)
        .bind(parse_date("start"))
        .bind(parse_date("end"))
        .bind(wallet_id)
        .bind(member_id)
        .bind(category_id)
        .bind(&kind)
        .bind(&status)
        .bind(search.clone())
        .fetch_one(&state.pool)
        .await?;

    let sql = format!("{SELECT} {filter} order by t.transaction_date desc, t.created_at desc limit $10 offset $11");
    let items = sqlx::query_as::<_, TxRow>(&sql)
        .bind(user.family_id)
        .bind(parse_date("start"))
        .bind(parse_date("end"))
        .bind(wallet_id)
        .bind(member_id)
        .bind(category_id)
        .bind(&kind)
        .bind(&status)
        .bind(search)
        .bind(per_page)
        .bind((page - 1) * per_page)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(json!({"items": items, "total": total, "page": page, "per_page": per_page})))
}

#[derive(Deserialize)]
pub struct TxInput {
    pub transaction_type: String,
    pub amount: Decimal,
    pub wallet_id: Uuid,
    pub transfer_wallet_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub member_id: Option<Uuid>,
    pub transaction_date: Option<NaiveDate>,
    pub description: Option<String>,
    pub reference_number: Option<String>,
    pub status: Option<String>,
    pub idempotency_key: Option<String>,
}

fn validate_input(input: &TxInput) -> AppResult<()> {
    if !matches!(
        input.transaction_type.as_str(),
        "income" | "expense" | "transfer" | "adjustment"
    ) {
        return Err(AppError::BadRequest("invalid transaction_type".into()));
    }
    if input.transaction_type == "transfer" && input.transfer_wallet_id.is_none() {
        return Err(AppError::BadRequest("transfer_wallet_id required for transfer".into()));
    }
    if input.transaction_type != "transfer" && input.transfer_wallet_id.is_some() {
        return Err(AppError::BadRequest("transfer_wallet_id only valid for transfer".into()));
    }
    if input.transaction_type == "transfer" && input.transfer_wallet_id == Some(input.wallet_id) {
        return Err(AppError::BadRequest("cannot transfer to the same wallet".into()));
    }
    if input.amount == Decimal::ZERO {
        return Err(AppError::BadRequest("amount cannot be zero".into()));
    }
    if input.transaction_type != "adjustment" && input.amount < Decimal::ZERO {
        return Err(AppError::BadRequest("amount must be positive".into()));
    }
    Ok(())
}

async fn fetch(pool: &sqlx::PgPool, family_id: Uuid, id: Uuid) -> AppResult<TxRow> {
    let sql = format!("{SELECT} where t.id = $1 and t.family_id = $2");
    sqlx::query_as::<_, TxRow>(&sql)
        .bind(id)
        .bind(family_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("transaction not found".into()))
}

/// Pastikan rujukan transaksi memang milik keluarga ini (dompet, tujuan, kategori, anggota).
async fn check_refs(pool: &sqlx::PgPool, family_id: Uuid, input: &TxInput) -> AppResult<()> {
    let wal: bool = sqlx::query_scalar("select exists(select 1 from wallets where id = $1 and family_id = $2 and is_active)")
        .bind(input.wallet_id).bind(family_id).fetch_one(pool).await?;
    if !wal { return Err(AppError::BadRequest("wallet not found".into())); }
    if let Some(tw) = input.transfer_wallet_id {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from wallets where id = $1 and family_id = $2 and is_active)")
            .bind(tw).bind(family_id).fetch_one(pool).await?;
        if !ok { return Err(AppError::BadRequest("transfer wallet not found".into())); }
    }
    if let Some(cid) = input.category_id {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from transaction_categories where id = $1 and family_id = $2 and is_active)")
            .bind(cid).bind(family_id).fetch_one(pool).await?;
        if !ok { return Err(AppError::BadRequest("category not found".into())); }
    }
    if let Some(mid) = input.member_id {
        let ok: bool = sqlx::query_scalar("select exists(select 1 from family_members where id = $1 and family_id = $2 and is_active)")
            .bind(mid).bind(family_id).fetch_one(pool).await?;
        if !ok { return Err(AppError::BadRequest("member not found".into())); }
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<TxInput>,
) -> AppResult<Json<TxRow>> {
    validate_input(&input)?;
    check_refs(&state.pool, user.family_id, &input).await?;
    let status = input.status.as_deref().unwrap_or("posted");
    if !matches!(status, "draft" | "posted") {
        return Err(AppError::BadRequest("status must be draft or posted".into()));
    }
    let date = match input.transaction_date {
        Some(d) => d,
        None => crate::tz::today(&state.pool, user.family_id).await,
    };

    let mut tx = state.pool.begin().await?;
    if input.transaction_type == "expense" && status == "posted" {
        crate::ledger::check_free_balance(&mut tx, user.family_id, input.wallet_id, input.amount).await?;
    }
    let inserted = sqlx::query_scalar::<_, Uuid>(
        "insert into transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id, created_by,
            transaction_type, amount, transaction_date, description, reference_number, status, idempotency_key)
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
         returning id",
    )
    .bind(user.family_id)
    .bind(input.wallet_id)
    .bind(input.transfer_wallet_id)
    .bind(input.category_id)
    .bind(input.member_id)
    .bind(user.user_id)
    .bind(&input.transaction_type)
    .bind(input.amount)
    .bind(date)
    .bind(input.description.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()))
    .bind(input.reference_number.as_deref().filter(|s| !s.is_empty()))
    .bind(status)
    .bind(input.idempotency_key.as_deref())
    .fetch_one(&mut *tx)
    .await;

    let id = match inserted {
        Ok(id) => id,
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            // duplicate request: return the transaction that already exists
            tx.rollback().await.ok();
            if let Some(key) = input.idempotency_key.as_deref() {
                let sql = format!("{SELECT} where t.family_id = $1 and t.idempotency_key = $2");
                let existing = sqlx::query_as::<_, TxRow>(&sql)
                    .bind(user.family_id)
                    .bind(key)
                    .fetch_optional(&state.pool)
                    .await?
                    .ok_or_else(|| AppError::Conflict("duplicate transaction".into()))?;
                return Ok(Json(existing));
            }
            return Err(AppError::Conflict("duplicate transaction".into()));
        }
        Err(e) => return Err(e.into()),
    };

    if status == "posted" {
        ledger::post(
            &mut tx,
            user.family_id,
            id,
            &input.transaction_type,
            input.wallet_id,
            input.transfer_wallet_id,
            input.category_id,
            input.amount,
            date,
        )
        .await?;
    }
    tx.commit().await?;

    crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.create", "transaction", Some(id), json!({"status": status})).await;
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let row = fetch(&state.pool, user.family_id, id).await?;
    let attachments = sqlx::query_as::<_, (Uuid, String, String, i64)>(
        "select id, original_name, mime, size_bytes from attachments where transaction_id = $1 order by created_at",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(json!({
        "transaction": row,
        "attachments": attachments.iter().map(|a| json!({"id": a.0, "name": a.1, "mime": a.2, "size": a.3})).collect::<Vec<_>>()
    })))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<TxInput>,
) -> AppResult<Json<TxRow>> {
    validate_input(&input)?;
    check_refs(&state.pool, user.family_id, &input).await?;
    let existing = fetch(&state.pool, user.family_id, id).await?;
    if existing.status != "draft" {
        return Err(AppError::Conflict("only draft transactions can be edited".into()));
    }
    let status = input.status.as_deref().unwrap_or("draft");
    if !matches!(status, "draft" | "posted") {
        return Err(AppError::BadRequest("status must be draft or posted".into()));
    }
    let date = input.transaction_date.unwrap_or(existing.transaction_date);

    let mut tx = state.pool.begin().await?;
    let locked: Option<String> = sqlx::query_scalar(
        "select status from transactions where id = $1 and family_id = $2 for update",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&mut *tx)
    .await?;
    if locked.as_deref() != Some("draft") {
        return Err(AppError::Conflict("only draft transactions can be edited".into()));
    }
    if status == "posted" && input.transaction_type == "expense" {
        ledger::check_free_balance(&mut tx, user.family_id, input.wallet_id, input.amount).await?;
    }
    sqlx::query(
        "update transactions set wallet_id = $1, transfer_wallet_id = $2, category_id = $3, member_id = $4,
            transaction_type = $5, amount = $6, transaction_date = $7, description = $8,
            reference_number = $9, status = $10, updated_at = now()
         where id = $11 and family_id = $12",
    )
    .bind(input.wallet_id)
    .bind(input.transfer_wallet_id)
    .bind(input.category_id)
    .bind(input.member_id)
    .bind(&input.transaction_type)
    .bind(input.amount)
    .bind(date)
    .bind(input.description.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()))
    .bind(input.reference_number.as_deref().filter(|s| !s.is_empty()))
    .bind(status)
    .bind(id)
    .bind(user.family_id)
    .execute(&mut *tx)
    .await?;

    if status == "posted" {
        ledger::post(
            &mut tx,
            user.family_id,
            id,
            &input.transaction_type,
            input.wallet_id,
            input.transfer_wallet_id,
            input.category_id,
            input.amount,
            date,
        )
        .await?;
    }
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.update", "transaction", Some(id), json!({"status": status})).await;
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

pub async fn post_tx(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<TxRow>> {
    let mut tx = state.pool.begin().await?;
    let sql = format!("{SELECT} where t.id = $1 and t.family_id = $2 for update of t");
    let existing = sqlx::query_as::<_, TxRow>(&sql)
        .bind(id)
        .bind(user.family_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("transaction not found".into()))?;
    if existing.status == "posted" {
        tx.rollback().await.ok();
        return Ok(Json(existing));
    }
    if existing.status != "draft" {
        return Err(AppError::Conflict("transaction already reversed".into()));
    }
    if !matches!(existing.transaction_type.as_str(), "income" | "expense" | "transfer" | "adjustment") {
        return Err(AppError::BadRequest("unsupported transaction type".into()));
    }
    if existing.transaction_type == "expense" {
        ledger::check_free_balance(&mut tx, user.family_id, existing.wallet_id, existing.amount).await?;
    }
    ledger::post(
        &mut tx,
        user.family_id,
        id,
        &existing.transaction_type,
        existing.wallet_id,
        existing.transfer_wallet_id,
        existing.category_id,
        existing.amount,
        existing.transaction_date,
    )
    .await?;
    sqlx::query("update transactions set status = 'posted', updated_at = now() where id = $1 and family_id = $2")
        .bind(id)
        .bind(user.family_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.post", "transaction", Some(id), json!({})).await;
    Ok(Json(fetch(&state.pool, user.family_id, id).await?))
}

pub async fn reverse(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<TxRow>> {
    let mut tx = state.pool.begin().await?;
    let sql = format!("{SELECT} where t.id = $1 and t.family_id = $2 for update of t");
    let existing = sqlx::query_as::<_, TxRow>(&sql)
        .bind(id)
        .bind(user.family_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("transaction not found".into()))?;
    if existing.status != "posted" {
        return Err(AppError::Conflict("only posted transactions can be reversed".into()));
    }
    if existing.transaction_type == "reversal" {
        return Err(AppError::Conflict("a reversal cannot be reversed".into()));
    }
    if matches!(existing.transaction_type.as_str(), "allocation" | "allocation_release") {
        return Err(AppError::Conflict("goal allocation cannot be reversed; release it from the goal".into()));
    }
    let entries: Vec<(Uuid, Decimal, Decimal)> =
        sqlx::query_as("select account_id, debit, credit from ledger_entries where transaction_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    if entries.is_empty() {
        return Err(AppError::Internal("posted transaction has no ledger entries".into()));
    }
    let reversal_id: Uuid = sqlx::query_scalar(
        "insert into transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id, created_by,
            transaction_type, amount, transaction_date, description, status, reversal_of)
         values ($1,$2,$3,$4,$5,$6,'reversal',$7,$8,$9,'posted',$10) returning id",
    )
    .bind(user.family_id)
    .bind(existing.wallet_id)
    .bind(existing.transfer_wallet_id)
    .bind(existing.category_id)
    .bind(existing.member_id)
    .bind(user.user_id)
    .bind(existing.amount)
    .bind(existing.transaction_date)
    .bind(format!(
        "Pembatalan: {}",
        existing.description.clone().unwrap_or_default()
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    for (account_id, debit, credit) in entries {
        sqlx::query(
            "insert into ledger_entries (family_id, transaction_id, account_id, debit, credit, entry_date)
             values ($1,$2,$3,$4,$5,$6)",
        )
        .bind(user.family_id)
        .bind(reversal_id)
        .bind(account_id)
        .bind(credit)
        .bind(debit)
        .bind(existing.transaction_date)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("update transactions set status = 'reversed', updated_at = now() where id = $1 and family_id = $2")
        .bind(id)
        .bind(user.family_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.reverse", "transaction", Some(id), json!({"reversal_id": reversal_id})).await;
    Ok(Json(fetch(&state.pool, user.family_id, reversal_id).await?))
}

/// Ganti transaksi yang sudah diposting: reversal transaksi lama + transaksi baru dalam satu DB transaksi.
/// Dipakai untuk memperbaiki kesalahan input tanpa menghapus jejak ledger.
pub async fn replace(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<TxInput>,
) -> AppResult<Json<TxRow>> {
    validate_input(&input)?;
    check_refs(&state.pool, user.family_id, &input).await?;
    let existing = fetch(&state.pool, user.family_id, id).await?;
    if existing.transaction_type == "reversal" {
        return Err(AppError::Conflict("a reversal cannot be replaced".into()));
    }
    if matches!(existing.transaction_type.as_str(), "allocation" | "allocation_release") {
        return Err(AppError::Conflict("goal allocation cannot be replaced".into()));
    }
    if existing.status == "reversed" {
        return Err(AppError::Conflict("reversed transaction cannot be edited".into()));
    }
    let status = input.status.as_deref().unwrap_or("posted");
    if !matches!(status, "draft" | "posted") {
        return Err(AppError::BadRequest("status must be draft or posted".into()));
    }
    let date = match input.transaction_date {
        Some(d) => d,
        None => crate::tz::today(&state.pool, user.family_id).await,
    };
    let desc = input.description.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty());

    let mut tx = state.pool.begin().await?;
    let locked: Option<String> = sqlx::query_scalar(
        "select status from transactions where id = $1 and family_id = $2 for update",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&mut *tx)
    .await?;
    if locked.as_deref() == Some("reversed") {
        return Err(AppError::Conflict("reversed transaction cannot be edited".into()));
    }
    if locked.as_deref() != Some(existing.status.as_str()) {
        return Err(AppError::Conflict("transaction changed, reload and retry".into()));
    }
    if existing.status == "posted" {
        let entries: Vec<(Uuid, Decimal, Decimal)> =
            sqlx::query_as("select account_id, debit, credit from ledger_entries where transaction_id = $1")
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;
        if entries.is_empty() {
            return Err(AppError::Internal("posted transaction has no ledger entries".into()));
        }
        let reversal_id: Uuid = sqlx::query_scalar(
            "insert into transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id, created_by,
                transaction_type, amount, transaction_date, description, status, reversal_of)
             values ($1,$2,$3,$4,$5,$6,'reversal',$7,$10,$8,'posted',$9) returning id",
        )
        .bind(user.family_id)
        .bind(existing.wallet_id)
        .bind(existing.transfer_wallet_id)
        .bind(existing.category_id)
        .bind(existing.member_id)
        .bind(user.user_id)
        .bind(existing.amount)
        .bind(format!("Pembatalan: {}", existing.description.clone().unwrap_or_default()))
        .bind(id)
        .bind(existing.transaction_date)
        .fetch_one(&mut *tx)
        .await?;
        for (account_id, debit, credit) in entries {
            sqlx::query(
                "insert into ledger_entries (family_id, transaction_id, account_id, debit, credit, entry_date)
                 values ($1,$2,$3,$4,$5,$6)",
            )
            .bind(user.family_id)
            .bind(reversal_id)
            .bind(account_id)
            .bind(credit)
            .bind(debit)
            .bind(existing.transaction_date)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("update transactions set status = 'reversed', updated_at = now() where id = $1 and family_id = $2")
            .bind(id)
            .bind(user.family_id)
            .execute(&mut *tx)
            .await?;
    }

    let new_id: Uuid = sqlx::query_scalar(
        "insert into transactions (family_id, wallet_id, transfer_wallet_id, category_id, member_id, created_by,
            transaction_type, amount, transaction_date, description, reference_number, status)
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) returning id",
    )
    .bind(user.family_id)
    .bind(input.wallet_id)
    .bind(input.transfer_wallet_id)
    .bind(input.category_id)
    .bind(input.member_id)
    .bind(user.user_id)
    .bind(&input.transaction_type)
    .bind(input.amount)
    .bind(date)
    .bind(desc)
    .bind(input.reference_number.as_deref().filter(|s| !s.is_empty()))
    .bind(status)
    .fetch_one(&mut *tx)
    .await?;

    if status == "posted" {
        if input.transaction_type == "expense" {
            ledger::check_free_balance(&mut tx, user.family_id, input.wallet_id, input.amount).await?;
        }
        ledger::post(
            &mut tx,
            user.family_id,
            new_id,
            &input.transaction_type,
            input.wallet_id,
            input.transfer_wallet_id,
            input.category_id,
            input.amount,
            date,
        )
        .await?;
    }
    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.replace", "transaction", Some(id), json!({"new_id": new_id})).await;
    Ok(Json(fetch(&state.pool, user.family_id, new_id).await?))
}

const ALLOWED_MIME: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "application/pdf"];

pub async fn upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    mut multipart: Multipart,
) -> AppResult<Json<Value>> {
    fetch(&state.pool, user.family_id, id).await?;
    let mut saved = Vec::new();
    while let Some(field) = multipart.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
        let filename = field.file_name().unwrap_or("bukti").to_string();
        let mime = field.content_type().unwrap_or("application/octet-stream").to_string();
        if !ALLOWED_MIME.contains(&mime.as_str()) {
            return Err(AppError::BadRequest("unsupported file type".into()));
        }
        let data = field.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
        if data.len() > 10 * 1024 * 1024 {
            return Err(AppError::BadRequest("file too large (max 10MB)".into()));
        }
        let magic_ok = match mime.as_str() {
            "image/jpeg" => data.starts_with(&[0xFF, 0xD8, 0xFF]),
            "image/png" => data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            "image/webp" => data.len() > 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP",
            _ => data.starts_with(b"%PDF-"),
        };
        if !magic_ok {
            return Err(AppError::BadRequest("file content does not match its type".into()));
        }
        let ext = match mime.as_str() {
            "image/jpeg" => "jpg",
            "image/png" => "png",
            "image/webp" => "webp",
            _ => "pdf",
        };
        let stored = format!("{}/{}.{ext}", state.cfg.uploads(), Uuid::new_v4());
        tokio::fs::create_dir_all(state.cfg.uploads())
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        tokio::fs::write(&stored, &data)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        let att_id: Uuid = sqlx::query_scalar(
            "insert into attachments (family_id, transaction_id, path, original_name, mime, size_bytes)
             values ($1,$2,$3,$4,$5,$6) returning id",
        )
        .bind(user.family_id)
        .bind(id)
        .bind(&stored)
        .bind(&filename)
        .bind(&mime)
        .bind(data.len() as i64)
        .fetch_one(&state.pool)
        .await?;
        saved.push(json!({"id": att_id, "name": filename, "mime": mime}));
    }
    if !saved.is_empty() {
        crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.attachment.upload", "transaction", Some(id), json!({"count": saved.len()})).await;
    }
    Ok(Json(json!({"attachments": saved})))
}

fn percent_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || ".-_".contains(b as char) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect()
}

pub async fn download_attachment(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "select path, mime, original_name from attachments where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?;
    let (path, mime, name) = row.ok_or(AppError::NotFound("attachment not found".into()))?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "transaction.attachment.download", "attachment", Some(id), json!({})).await;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("attachment file missing".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (
                header::CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"{}\"; filename*=UTF-8''{}",
                    name.chars().map(|c| if c.is_ascii_alphanumeric() || "._- ".contains(c) { c } else { '_' }).collect::<String>().replace('"', ""),
                    percent_encode(&name)
                ),
            ),
        ],
        bytes,
    )
        .into_response())
}
