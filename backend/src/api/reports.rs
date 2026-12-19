use axum::extract::{Query, State};
use axum::Json;
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::AppResult;

fn dates(q: &HashMap<String, String>, today: NaiveDate) -> (NaiveDate, NaiveDate) {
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

/// Granularitas bucket arus kas; nilai tak dikenal jatuh ke bulan.
fn bucket_unit(q: &HashMap<String, String>) -> &'static str {
    match q.get("interval").map(|s| s.as_str()) {
        Some("day") => "day",
        Some("week") => "week",
        Some("year") => "year",
        _ => "month",
    }
}

#[derive(Clone, Copy, Default)]
struct Filter {
    wallet: Option<Uuid>,
    member: Option<Uuid>,
    category: Option<Uuid>,
}

impl Filter {
    fn new(q: &HashMap<String, String>) -> Self {
        // terima dua gaya nama parameter: pendek (wallet/member/category) dan panjang (wallet_id/...)
        let id = |a: &str, b: &str| {
            q.get(a)
                .or_else(|| q.get(b))
                .and_then(|v| Uuid::parse_str(v).ok())
        };
        Self { wallet: id("wallet_id", "wallet"), member: id("member_id", "member"), category: id("category_id", "category") }
    }
}

pub async fn summary(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let today = crate::tz::today(&state.pool, user.family_id).await;
    let (start, end) = dates(&q, today);
    let f = Filter::new(&q);
    let sum = |kind: &'static str| {
        let pool = state.pool.clone();
        async move {
            let v: Decimal = sqlx::query_scalar(
                "select coalesce(sum(case
                     when t.transaction_type = $2 and t.status in ('posted','reversed') then t.amount
                     when t.transaction_type = 'reversal' and o.transaction_type = $2 then -t.amount
                     else 0 end),0)
                 from transactions t
                 left join transactions o on o.id = t.reversal_of
                 left join wallets w on w.id = t.wallet_id
                 where t.family_id = $1 and t.status in ('posted','reversed')
                   and t.transaction_type in ($2, 'reversal')
                   and t.transaction_date between $3 and $4
                   and ($5::uuid is null or t.wallet_id = $5)
                   and ($6::uuid is null or coalesce(t.member_id, w.owner_member_id) = $6)
                   and ($7::uuid is null or t.category_id = $7)",
            )
            .bind(user.family_id).bind(kind).bind(start).bind(end)
            .bind(f.wallet).bind(f.member).bind(f.category)
            .fetch_one(&pool)
            .await?;
            Ok::<Decimal, sqlx::Error>(v)
        }
    };
    let income = sum("income").await?;
    let expense = sum("expense").await?;
    let transfer = sum("transfer").await?;

    // Aset mengikuti filter: dompet terpilih dan/atau dompet milik anggota terpilih.
    // Total aset = saldo dompet + saldo akun target (dana teralokasi tetap aset).
    let (assets, allocated, free): (Decimal, Decimal, Decimal) = sqlx::query_as(
        "select
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id
                      join wallets w on w.id = a.wallet_id
                      where w.family_id = $1
                        and ($2::uuid is null or w.id = $2)
                        and ($3::uuid is null or w.owner_member_id = $3)), 0)
            + coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id
                      join savings_goals g on g.id = a.goal_id
                      where a.family_id = $1 and a.goal_id is not null
                        and $2::uuid is null
                        and ($3::uuid is null or g.owner_member_id = $3)), 0),
            coalesce((select sum(ga.amount) from goal_allocations ga
                      join wallets w on w.id = ga.wallet_id
                      where ga.family_id = $1 and ga.status = 'active'
                        and ($2::uuid is null or w.id = $2)
                        and ($3::uuid is null or w.owner_member_id = $3)), 0),
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id
                      join wallets w on w.id = a.wallet_id
                      where w.family_id = $1
                        and ($2::uuid is null or w.id = $2)
                        and ($3::uuid is null or w.owner_member_id = $3)), 0)",
    )
    .bind(user.family_id).bind(f.wallet).bind(f.member)
    .fetch_one(&state.pool)
    .await?;

    let wallets: i64 = sqlx::query_scalar(
        "select count(*) from wallets where family_id = $1 and is_active
           and ($2::uuid is null or id = $2) and ($3::uuid is null or owner_member_id = $3)",
    )
    .bind(user.family_id).bind(f.wallet).bind(f.member)
    .fetch_one(&state.pool).await?;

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
    let today = crate::tz::today(&state.pool, user.family_id).await;
    let (start, end) = dates(&q, today);
    let f = Filter::new(&q);
    let sql = format!(
        "select date_trunc('{}', t.transaction_date)::date as bucket,
                coalesce(sum(case when t.transaction_type = 'income' then t.amount
                                  when t.transaction_type = 'reversal' and o.transaction_type = 'income' then -t.amount
                                  else 0 end), 0),
                coalesce(sum(case when t.transaction_type = 'expense' then t.amount
                                  when t.transaction_type = 'reversal' and o.transaction_type = 'expense' then -t.amount
                                  else 0 end), 0)
         from transactions t left join transactions o on o.id = t.reversal_of
         left join wallets w on w.id = t.wallet_id
         where t.family_id = $1 and t.status in ('posted','reversed')
           and t.transaction_type in ('income','expense','reversal')
           and t.transaction_date between $2 and $3
           and ($4::uuid is null or t.wallet_id = $4)
           and ($5::uuid is null or coalesce(t.member_id, w.owner_member_id) = $5)
           and ($6::uuid is null or t.category_id = $6)
         group by bucket order by bucket",
        bucket_unit(&q)
    );
    let rows: Vec<(NaiveDate, Decimal, Decimal)> = sqlx::query_as(&sql)
        .bind(user.family_id).bind(start).bind(end)
        .bind(f.wallet).bind(f.member).bind(f.category)
        .fetch_all(&state.pool).await?;
    Ok(Json(
        rows.into_iter()
            .map(|(d, i, e)| json!({"period": d, "income": i, "expense": e, "net": i - e}))
            .collect(),
    ))
}

async fn grouped(
    state: &AppState,
    family_id: Uuid,
    start: NaiveDate,
    end: NaiveDate,
    kind: &str,
    f: Filter,
) -> AppResult<Vec<Value>> {
    let rows: Vec<(Option<String>, Decimal, i64)> = sqlx::query_as(
        "select coalesce(c.name, 'Tanpa kategori'),
                sum(case when t.transaction_type = $2 then t.amount
                         when t.transaction_type = 'reversal' and o.transaction_type = $2 then -t.amount
                         else 0 end),
                count(*) filter (where t.transaction_type = $2 and t.status = 'posted')
         from transactions t left join transactions o on o.id = t.reversal_of
         left join transaction_categories c on c.id = t.category_id
         left join wallets w on w.id = t.wallet_id
         where t.family_id = $1 and t.status in ('posted','reversed')
           and t.transaction_type in ($2, 'reversal')
           and t.transaction_date between $3 and $4
           and ($5::uuid is null or t.wallet_id = $5)
           and ($6::uuid is null or coalesce(t.member_id, w.owner_member_id) = $6)
           and ($7::uuid is null or t.category_id = $7)
         group by c.name order by 2 desc",
    )
    .bind(family_id).bind(kind).bind(start).bind(end)
    .bind(f.wallet).bind(f.member).bind(f.category)
    .fetch_all(&state.pool).await?;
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
    let today = crate::tz::today(&state.pool, user.family_id).await;
    let (start, end) = dates(&q, today);
    Ok(Json(grouped(&state, user.family_id, start, end, "expense", Filter::new(&q)).await?))
}

pub async fn income(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let today = crate::tz::today(&state.pool, user.family_id).await;
    let (start, end) = dates(&q, today);
    Ok(Json(grouped(&state, user.family_id, start, end, "income", Filter::new(&q)).await?))
}

pub async fn wallets(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let f = Filter::new(&q);
    let rows: Vec<(Uuid, String, String, Option<String>, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select w.id, w.name, w.type, m.name,
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0),
            coalesce((select sum(ga.amount) from goal_allocations ga
                where ga.wallet_id = w.id and ga.status = 'active'), 0),
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0)
         from wallets w left join family_members m on m.id = w.owner_member_id
         where w.family_id = $1 and w.is_active
           and ($2::uuid is null or w.id = $2)
           and ($3::uuid is null or w.owner_member_id = $3)
         order by w.name",
    )
    .bind(user.family_id).bind(f.wallet).bind(f.member)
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
    let today = crate::tz::today(&state.pool, user.family_id).await;
    let (start, end) = dates(&q, today);
    let f = Filter::new(&q);
    let rows: Vec<(Option<String>, Decimal, Decimal)> = sqlx::query_as(
        "select coalesce(m.name, 'Keluarga'),
            coalesce(sum(case when t.transaction_type = 'income' then t.amount
                              when t.transaction_type = 'reversal' and o.transaction_type = 'income' then -t.amount
                              else 0 end), 0),
            coalesce(sum(case when t.transaction_type = 'expense' then t.amount
                              when t.transaction_type = 'reversal' and o.transaction_type = 'expense' then -t.amount
                              else 0 end), 0)
         from transactions t left join transactions o on o.id = t.reversal_of
         left join wallets w on w.id = t.wallet_id
         left join family_members m on m.id = coalesce(t.member_id, w.owner_member_id)
         where t.family_id = $1 and t.status in ('posted','reversed')
           and t.transaction_type in ('income','expense','reversal')
           and t.transaction_date between $2 and $3
           and ($4::uuid is null or t.wallet_id = $4)
           and ($5::uuid is null or coalesce(t.member_id, w.owner_member_id) = $5)
           and ($6::uuid is null or t.category_id = $6)
         group by m.name order by m.name nulls last",
    )
    .bind(user.family_id).bind(start).bind(end)
    .bind(f.wallet).bind(f.member).bind(f.category)
    .fetch_all(&state.pool).await?;
    Ok(Json(rows.into_iter().map(|(n, i, e)| json!({"member": n, "income": i, "expense": e})).collect()))
}

/// Saldo per akun ledger + status keseimbangan; dasar rekonsiliasi manual.
pub async fn reconciliation(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let rows: Vec<(String, String, String, Decimal, Decimal)> = sqlx::query_as(
        "select a.code, a.name, a.account_type, coalesce(sum(e.debit),0), coalesce(sum(e.credit),0)
         from ledger_accounts a left join ledger_entries e on e.account_id = a.id
         where a.family_id = $1
         group by a.code, a.name, a.account_type order by a.account_type, a.code",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    let (mut debit, mut credit) = (Decimal::ZERO, Decimal::ZERO);
    let accounts: Vec<Value> = rows
        .into_iter()
        .map(|(code, name, kind, d, c)| {
            debit += d;
            credit += c;
            json!({"code": code, "name": name, "account_type": kind, "debit": d, "credit": c, "balance": d - c})
        })
        .collect();
    Ok(Json(json!({
        "debit": debit, "credit": credit, "difference": debit - credit,
        "balanced": debit == credit, "accounts": accounts
    })))
}

/// Progres tiap target tabungan beserta sisa yang harus dikumpulkan.
pub async fn savings(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let f = Filter::new(&q);
    let rows: Vec<(Uuid, String, String, Decimal, Option<NaiveDate>, Decimal)> = sqlx::query_as(
        "select g.id, g.name, g.status, g.target_amount, g.target_date,
            coalesce((select sum(a.amount) from goal_allocations a
                      where a.goal_id = g.id and a.status = 'active'), 0)
         from savings_goals g where g.family_id = $1
           and ($2::uuid is null or g.owner_member_id = $2)
         order by g.status, g.created_at desc",
    )
    .bind(user.family_id).bind(f.member)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.into_iter().map(|(id, name, status, target, due, allocated)| {
        let percent = if target > Decimal::ZERO {
            (allocated / target * Decimal::from(100)).round_dp(1).min(Decimal::from(100))
        } else {
            Decimal::ZERO
        };
        json!({
            "id": id, "name": name, "status": status, "target_amount": target,
            "target_date": due, "allocated": allocated,
            "remaining": (target - allocated).max(Decimal::ZERO), "percent": percent
        })
    }).collect()))
}


/// Ringkasan per anggota untuk kartu geser (saldo pribadi, dompet miliknya, arus kas periode).
pub async fn people(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let today = crate::tz::today(&state.pool, user.family_id).await;
    let (start, end) = dates(&q, today);
    let rows: Vec<(Uuid, String, Option<String>, Decimal, Decimal, Decimal, Decimal, i64)> = sqlx::query_as(
        "select m.id, m.name, m.relationship,
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id
                      join wallets w on w.id = a.wallet_id
                      where w.family_id = $1 and w.owner_member_id = m.id and w.is_active), 0),
            coalesce((select sum(ga.amount) from goal_allocations ga
                      join wallets w on w.id = ga.wallet_id
                      where ga.family_id = $1 and ga.status = 'active' and w.owner_member_id = m.id), 0),
            coalesce((select sum(t.amount) from transactions t join wallets w on w.id = t.wallet_id
                      where t.family_id = $1 and t.status = 'posted'
                        and coalesce(t.member_id, w.owner_member_id) = m.id
                        and t.transaction_type = 'income' and t.transaction_date between $2 and $3), 0),
            coalesce((select sum(t.amount) from transactions t join wallets w on w.id = t.wallet_id
                      where t.family_id = $1 and t.status = 'posted'
                        and coalesce(t.member_id, w.owner_member_id) = m.id
                        and t.transaction_type = 'expense' and t.transaction_date between $2 and $3), 0),
            (select count(*) from transactions t join wallets w on w.id = t.wallet_id
                      where t.family_id = $1 and t.status = 'posted'
                        and t.transaction_type not in ('allocation','allocation_release')
                        and coalesce(t.member_id, w.owner_member_id) = m.id
                        and t.transaction_date between $2 and $3)
         from family_members m
         where m.family_id = $1 and m.is_active
         order by m.name",
    )
    .bind(user.family_id).bind(start).bind(end)
    .fetch_all(&state.pool)
    .await?;

    let wallets: Vec<(Uuid, Uuid, String, String, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select w.owner_member_id, w.id, w.name, w.type,
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0),
            coalesce((select sum(ga.amount) from goal_allocations ga
                      where ga.wallet_id = w.id and ga.status = 'active'), 0),
            coalesce((select sum(e.debit - e.credit) from ledger_entries e
                      join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0)
         from wallets w
         where w.family_id = $1 and w.is_active and w.owner_member_id is not null
         order by w.name",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    let mut by_owner: HashMap<Uuid, Vec<Value>> = HashMap::new();
    for (owner, id, name, t, balance, allocated, free_balance) in wallets {
        by_owner.entry(owner).or_default().push(json!({
            "id": id, "name": name, "type": t,
            "balance": balance, "allocated": allocated, "free_balance": free_balance
        }));
    }

    let goals: Vec<(Uuid, String, Decimal, Decimal)> = sqlx::query_as(
        "select g.owner_member_id, g.name, g.target_amount,
            coalesce((select sum(a.amount) from goal_allocations a where a.goal_id = g.id and a.status = 'active'), 0)
         from savings_goals g where g.family_id = $1 and g.status = 'active' and g.owner_member_id is not null
         order by g.created_at desc",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    let mut goals_by_owner: HashMap<Uuid, Vec<Value>> = HashMap::new();
    for (owner, name, target_amount, allocated) in goals {
        goals_by_owner.entry(owner).or_default().push(json!({
            "name": name, "target_amount": target_amount, "allocated": allocated
        }));
    }

    Ok(Json(rows.into_iter().map(|(id, name, relationship, balance, allocated, income, expense, tx_count)| {
        json!({
            "id": id, "name": name, "relationship": relationship,
            "balance": balance, "allocated": allocated, "free_balance": balance,
            "income": income, "expense": expense, "net": income - expense, "transaction_count": tx_count,
            "wallets": by_owner.remove(&id).unwrap_or_default(),
            "goals": goals_by_owner.remove(&id).unwrap_or_default(),
        })
    }).collect()))
}

pub async fn overview(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let f = Filter::new(&q);
    let summary = summary(State(state.clone()), user.clone(), Query(q)).await?.0;
    let recent: Vec<Value> = sqlx::query_as::<_, (Uuid, String, Decimal, NaiveDate, Option<String>, Option<String>, String)>(
        "select t.id, t.transaction_type, t.amount, t.transaction_date, t.description, w.name, t.status
         from transactions t join wallets w on w.id = t.wallet_id
         where t.family_id = $1 and t.status in ('posted','reversed')
           and ($2::uuid is null or coalesce(t.member_id, w.owner_member_id) = $2)
           and ($3::uuid is null or t.wallet_id = $3)
         order by t.transaction_date desc, t.created_at desc limit 8",
    )
    .bind(user.family_id).bind(f.member).bind(f.wallet)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|r| json!({"id": r.0, "type": r.1, "amount": r.2, "date": r.3, "description": r.4, "wallet": r.5, "status": r.6}))
    .collect();
    let upcoming: Vec<Value> = sqlx::query_as::<_, (Uuid, String, Decimal, NaiveDate, String)>(
        "select id, name, amount, due_date, status from bills
         where family_id = $1 and status = 'unpaid' order by due_date limit 5",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|r| json!({"id": r.0, "name": r.1, "amount": r.2, "due_date": r.3, "status": r.4}))
    .collect();
    let goals: Vec<Value> = sqlx::query_as::<_, (Uuid, String, Decimal, Decimal)>(
        "select g.id, g.name, g.target_amount,
            coalesce((select sum(a.amount) from goal_allocations a where a.goal_id = g.id and a.status = 'active'), 0)
         from savings_goals g where g.family_id = $1 and g.status = 'active'
           and ($2::uuid is null or g.owner_member_id = $2)
         order by g.created_at desc limit 5",
    )
    .bind(user.family_id).bind(f.member)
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

pub async fn charts(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let flow = cash_flow(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    let expense = expenses(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    let wallet_rows = wallets(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    let saving_rows = savings(State(state.clone()), user.clone(), Query(q.clone())).await?.0;
    Ok(Json(json!({
        "cash_flow": flow,
        "expenses_by_category": expense,
        "wallets": wallet_rows,
        "savings": saving_rows
    })))
}

pub async fn recent_transactions(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query_as::<_, (Uuid, String, Decimal, NaiveDate, Option<String>, String)>(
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