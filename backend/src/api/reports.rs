use axum::extract::{Query, State};
use axum::Json;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::auth::{AppState, AuthUser};
use crate::error::AppResult;

fn dates(q: &HashMap<String, String>) -> (NaiveDate, NaiveDate) {
    let today = chrono::Utc::now().date_naive();
    let start = q
        .get("start")
        .and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today));
    let end = q
        .get("end")
        .and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok())
        .unwrap_or(today);
    (start, end)
}

pub async fn summary(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let (start, end) = dates(&q);
    let income: Decimal = sqlx::query_scalar(
        "select coalesce(sum(amount),0) from transactions
         where family_id = $1 and status = 'posted' and transaction_type = 'income'
           and transaction_date between $2 and $3",
    )
    .bind(user.family_id).bind(start).bind(end).fetch_one(&state.pool).await?;
    let expense: Decimal = sqlx::query_scalar(
        "select coalesce(sum(amount),0) from transactions
         where family_id = $1 and status = 'posted' and transaction_type = 'expense'
           and transaction_date between $2 and $3",
    )
    .bind(user.family_id).bind(start).bind(end).fetch_one(&state.pool).await?;
    let transfer: Decimal = sqlx::query_scalar(
        "select coalesce(sum(amount),0) from transactions
         where family_id = $1 and status = 'posted' and transaction_type = 'transfer'
           and transaction_date between $2 and $3",
    )
    .bind(user.family_id).bind(start).bind(end).fetch_one(&state.pool).await?;

    let (assets, allocated, free): (Decimal, Decimal, Decimal) = sqlx::query_as(
        "select
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id
                      join wallets w on w.id = a.wallet_id
                      where w.family_id = $1), 0),
            coalesce((select sum(amount) from goal_allocations where family_id = $1 and status = 'active'), 0),
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id
                      join wallets w on w.id = a.wallet_id
                      where w.family_id = $1), 0)
            - coalesce((select sum(amount) from goal_allocations where family_id = $1 and status = 'active'), 0)",
    )
    .bind(user.family_id)
    .fetch_one(&state.pool)
    .await?;

    let wallets: i64 = sqlx::query_scalar("select count(*) from wallets where family_id = $1 and is_active")
        .bind(user.family_id).fetch_one(&state.pool).await?;

    let balance_check: Option<Decimal> = sqlx::query_scalar(
        "select sum(debit) - sum(credit) from ledger_entries where family_id = $1",
    )
    .bind(user.family_id).fetch_one(&state.pool).await?;

    Ok(Json(json!({
        "start": start, "end": end,
        "income": income, "expense": expense, "transfer": transfer,
        "net": income - expense,
        "total_assets": assets, "allocated": allocated, "free_balance": free,
        "active_wallets": wallets,
        "ledger_imbalance": balance_check.unwrap_or(Decimal::ZERO)
    })))
}

pub async fn cash_flow(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let (start, end) = dates(&q);
    let rows: Vec<(NaiveDate, Decimal, Decimal)> = sqlx::query_as(
        "select date_trunc('month', transaction_date)::date as bucket,
                coalesce(sum(amount) filter (where transaction_type = 'income'), 0),
                coalesce(sum(amount) filter (where transaction_type = 'expense'), 0)
         from transactions
         where family_id = $1 and status = 'posted' and transaction_type in ('income','expense')
           and transaction_date between $2 and $3
         group by bucket order by bucket",
    )
    .bind(user.family_id).bind(start).bind(end).fetch_all(&state.pool).await?;
    Ok(Json(
        rows.into_iter()
            .map(|(d, i, e)| json!({"period": d, "income": i, "expense": e, "net": i - e}))
            .collect(),
    ))
}

async fn grouped(state: &AppState, family_id: uuid::Uuid, start: NaiveDate, end: NaiveDate, kind: &str) -> AppResult<Vec<Value>> {
    let rows: Vec<(Option<String>, Decimal, i64)> = sqlx::query_as(
        "select coalesce(c.name, 'Tanpa kategori'), sum(t.amount), count(*)
         from transactions t left join transaction_categories c on c.id = t.category_id
         where t.family_id = $1 and t.status = 'posted' and t.transaction_type = $2
           and t.transaction_date between $3 and $4
         group by c.name order by sum(t.amount) desc",
    )
    .bind(family_id).bind(kind).bind(start).bind(end).fetch_all(&state.pool).await?;
    Ok(rows
        .into_iter()
        .map(|(n, a, c)| json!({"name": n, "amount": a, "count": c}))
        .collect())
}

pub async fn expenses(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let (start, end) = dates(&q);
    Ok(Json(grouped(&state, user.family_id, start, end, "expense").await?))
}

pub async fn income(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let (start, end) = dates(&q);
    Ok(Json(grouped(&state, user.family_id, start, end, "income").await?))
}

pub async fn wallets(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<Value>>> {
    let rows: Vec<(uuid::Uuid, String, String, Option<String>, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select w.id, w.name, w.type, m.name,
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0),
            coalesce((select sum(ga.amount) from goal_allocations ga
                where ga.wallet_id = w.id and ga.status = 'active'), 0),
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0)
            - coalesce((select sum(ga.amount) from goal_allocations ga
                where ga.wallet_id = w.id and ga.status = 'active'), 0)
         from wallets w left join family_members m on m.id = w.owner_member_id
         where w.family_id = $1 and w.is_active order by w.name",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.into_iter().map(|(id, name, t, owner, bal, alloc, free)| json!({
        "id": id, "name": name, "type": t, "owner": owner,
        "balance": bal, "allocated": alloc, "free_balance": free
    })).collect()))
}

pub async fn members(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let (start, end) = dates(&q);
    let rows: Vec<(Option<String>, Decimal, Decimal)> = sqlx::query_as(
        "select coalesce(m.name, 'Keluarga'), 
            coalesce(sum(t.amount) filter (where t.transaction_type = 'income'), 0),
            coalesce(sum(t.amount) filter (where t.transaction_type = 'expense'), 0)
         from transactions t left join family_members m on m.id = t.member_id
         where t.family_id = $1 and t.status = 'posted' and t.transaction_date between $2 and $3
         group by m.name order by m.name nulls last",
    )
    .bind(user.family_id).bind(start).bind(end).fetch_all(&state.pool).await?;
    Ok(Json(rows.into_iter().map(|(n, i, e)| json!({"member": n, "income": i, "expense": e})).collect()))
}

pub async fn overview(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let q: HashMap<String, String> = HashMap::new();
    let summary = summary(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    let recent: Vec<Value> = sqlx::query_as::<_, (uuid::Uuid, String, Decimal, NaiveDate, Option<String>, Option<String>, String)>(
        "select t.id, t.transaction_type, t.amount, t.transaction_date, t.description, w.name, t.status
         from transactions t join wallets w on w.id = t.wallet_id
         where t.family_id = $1 order by t.transaction_date desc, t.created_at desc limit 8",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|r| json!({"id": r.0, "type": r.1, "amount": r.2, "date": r.3, "description": r.4, "wallet": r.5, "status": r.6}))
    .collect();
    let upcoming: Vec<Value> = sqlx::query_as::<_, (uuid::Uuid, String, Decimal, NaiveDate, String)>(
        "select id, name, amount, due_date, status from bills
         where family_id = $1 and status = 'unpaid' order by due_date limit 5",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|r| json!({"id": r.0, "name": r.1, "amount": r.2, "due_date": r.3, "status": r.4}))
    .collect();
    let goals: Vec<Value> = sqlx::query_as::<_, (uuid::Uuid, String, Decimal, Decimal)>(
        "select g.id, g.name, g.target_amount,
            coalesce((select sum(a.amount) from goal_allocations a where a.goal_id = g.id and a.status = 'active'), 0)
         from savings_goals g where g.family_id = $1 and g.status = 'active' order by g.created_at desc limit 5",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|r| json!({"id": r.0, "name": r.1, "target_amount": r.2, "allocated": r.3}))
    .collect();
    Ok(Json(json!({
        "summary": summary,
        "recent_transactions": recent,
        "upcoming_bills": upcoming,
        "goals": goals
    })))
}

pub async fn charts(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let q: HashMap<String, String> = HashMap::new();
    let flow = cash_flow(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    let expense = expenses(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    let wallet_rows = wallets(State(state), user.clone()).await?.0;
    Ok(Json(json!({"cash_flow": flow, "expenses_by_category": expense, "wallets": wallet_rows})))
}

pub async fn recent_transactions(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query_as::<_, (uuid::Uuid, String, Decimal, NaiveDate, Option<String>, String)>(
        "select t.id, t.transaction_type, t.amount, t.transaction_date, w.name, t.status
         from transactions t join wallets w on w.id = t.wallet_id
         where t.family_id = $1 order by t.transaction_date desc, t.created_at desc limit 20",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|r| json!({
        "id": r.0, "type": r.1, "amount": r.2, "date": r.3, "wallet": r.4, "status": r.5
    })).collect::<Vec<_>>())))
}

use chrono::Datelike;
