use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const EQUITY_ADJUST: &str = "EQ-ADJUST";
pub const INCOME_GENERAL: &str = "INC-GENERAL";
pub const EXPENSE_GENERAL: &str = "EXP-GENERAL";

pub async fn ensure_account(
    conn: &mut PgConnection,
    family_id: Uuid,
    code: &str,
    name: &str,
    account_type: &str,
    wallet_id: Option<Uuid>,
) -> AppResult<Uuid> {
    if let Some(id) =
        sqlx::query_scalar::<_, Uuid>("select id from ledger_accounts where family_id = $1 and code = $2")
            .bind(family_id)
            .bind(code)
            .fetch_optional(&mut *conn)
            .await?
    {
        return Ok(id);
    }
    let id: Uuid = sqlx::query_scalar(
        "insert into ledger_accounts (family_id, code, name, account_type, wallet_id)
         values ($1,$2,$3,$4,$5) returning id",
    )
    .bind(family_id)
    .bind(code)
    .bind(name)
    .bind(account_type)
    .bind(wallet_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| AppError::Internal(format!("ledger account {code}: {e}")))?;
    Ok(id)
}

pub async fn wallet_account(conn: &mut PgConnection, family_id: Uuid, wallet_id: Uuid) -> AppResult<Uuid> {
    let name: Option<String> = sqlx::query_scalar("select name from wallets where id = $1 and family_id = $2")
        .bind(wallet_id)
        .bind(family_id)
        .fetch_optional(&mut *conn)
        .await?;
    let name = name.ok_or_else(|| AppError::BadRequest("wallet not found".into()))?;
    ensure_account(conn, family_id, &format!("ASSET-{wallet_id}"), &name, "asset", Some(wallet_id)).await
}

async fn category_account(
    conn: &mut PgConnection,
    family_id: Uuid,
    category_id: Option<Uuid>,
    kind: &str,
) -> AppResult<Uuid> {
    let (code, name) = match category_id {
        Some(cid) => {
            let name: Option<String> = sqlx::query_scalar(
                "select name from transaction_categories where id = $1 and family_id = $2",
            )
            .bind(cid)
            .bind(family_id)
            .fetch_optional(&mut *conn)
            .await?;
            let name = name.ok_or_else(|| AppError::BadRequest("category not found".into()))?;
            (format!("{}-{cid}", kind.to_uppercase()), name)
        }
        None => (
            if kind == "income" { INCOME_GENERAL } else { EXPENSE_GENERAL }.to_string(),
            if kind == "income" { "Pemasukan Umum" } else { "Pengeluaran Umum" }.to_string(),
        ),
    };
    ensure_account(conn, family_id, &code, &name, kind, None).await
}

async fn insert_entry(
    conn: &mut PgConnection,
    family_id: Uuid,
    transaction_id: Uuid,
    account_id: Uuid,
    debit: Decimal,
    credit: Decimal,
    date: chrono::NaiveDate,
) -> AppResult<()> {
    sqlx::query(
        "insert into ledger_entries (family_id, transaction_id, account_id, debit, credit, entry_date)
         values ($1,$2,$3,$4,$5,$6)",
    )
    .bind(family_id)
    .bind(transaction_id)
    .bind(account_id)
    .bind(debit)
    .bind(credit)
    .bind(date)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Akun aset milik target: saldo dipakai untuk earmark dana goal.
pub async fn goal_account(
    conn: &mut PgConnection,
    family_id: Uuid,
    goal_id: Uuid,
    name: &str,
) -> AppResult<Uuid> {
    let code = format!("GOAL-{goal_id}");
    let acct = format!("Target: {name}");
    let id: Uuid = sqlx::query_scalar(
        "insert into ledger_accounts (family_id, code, name, account_type, goal_id)
         values ($1,$2,$3,'asset',$4)
         on conflict (family_id, code) do update set name = excluded.name
         returning id",
    )
    .bind(family_id)
    .bind(&code)
    .bind(&acct)
    .bind(goal_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| AppError::Internal(format!("ledger account {code}: {e}")))?;
    Ok(id)
}

/// Pindahkan dana dompet → akun target (kredit dompet, debit target).
pub async fn post_allocation(
    conn: &mut PgConnection,
    family_id: Uuid,
    transaction_id: Uuid,
    wallet_id: Uuid,
    goal_id: Uuid,
    goal_name: &str,
    amount: Decimal,
    date: chrono::NaiveDate,
) -> AppResult<()> {
    let zero = Decimal::ZERO;
    let wallet = wallet_account(conn, family_id, wallet_id).await?;
    let goal = goal_account(conn, family_id, goal_id, goal_name).await?;
    insert_entry(conn, family_id, transaction_id, goal, amount, zero, date).await?;
    insert_entry(conn, family_id, transaction_id, wallet, zero, amount, date).await?;
    Ok(())
}

/// Kembalikan dana target → dompet (rilis alokasi).
pub async fn post_allocation_release(
    conn: &mut PgConnection,
    family_id: Uuid,
    transaction_id: Uuid,
    wallet_id: Uuid,
    goal_id: Uuid,
    goal_name: &str,
    amount: Decimal,
    date: chrono::NaiveDate,
) -> AppResult<()> {
    let zero = Decimal::ZERO;
    let wallet = wallet_account(conn, family_id, wallet_id).await?;
    let goal = goal_account(conn, family_id, goal_id, goal_name).await?;
    insert_entry(conn, family_id, transaction_id, wallet, amount, zero, date).await?;
    insert_entry(conn, family_id, transaction_id, goal, zero, amount, date).await?;
    Ok(())
}

/// Tolak pengeluaran yang melebihi saldo dompet (dana target sudah keluar dari dompet).
pub async fn check_free_balance(
    conn: &mut PgConnection,
    family_id: Uuid,
    wallet_id: Uuid,
    amount: Decimal,
) -> AppResult<()> {
    let wallet: Option<Uuid> = sqlx::query_scalar(
        "select id from wallets where id = $1 and family_id = $2 for update",
    )
    .bind(wallet_id)
    .bind(family_id)
    .fetch_optional(&mut *conn)
    .await?;
    if wallet.is_none() {
        return Err(AppError::BadRequest("wallet not found".into()));
    }
    let free: Decimal = sqlx::query_scalar(
        "select coalesce((select sum(e.debit - e.credit) from ledger_entries e
                            join ledger_accounts a on a.id = e.account_id
                           where e.family_id = $1 and a.wallet_id = $2), 0)",
    )
    .bind(family_id)
    .bind(wallet_id)
    .fetch_one(&mut *conn)
    .await?;
    if amount > free {
        return Err(AppError::Conflict(format!(
            "expense exceeds free balance ({free})"
        )));
    }
    Ok(())
}

/// Writes balanced double-entry rows for a posted transaction.
pub async fn post(
    conn: &mut PgConnection,
    family_id: Uuid,
    transaction_id: Uuid,
    transaction_type: &str,
    wallet_id: Uuid,
    transfer_wallet_id: Option<Uuid>,
    category_id: Option<Uuid>,
    amount: Decimal,
    date: chrono::NaiveDate,
) -> AppResult<()> {
    let zero = Decimal::ZERO;
    match transaction_type {
        "income" => {
            let wallet = wallet_account(conn, family_id, wallet_id).await?;
            let income = category_account(conn, family_id, category_id, "income").await?;
            insert_entry(conn, family_id, transaction_id, wallet, amount, zero, date).await?;
            insert_entry(conn, family_id, transaction_id, income, zero, amount, date).await?;
        }
        "expense" => {
            let expense = category_account(conn, family_id, category_id, "expense").await?;
            let wallet = wallet_account(conn, family_id, wallet_id).await?;
            insert_entry(conn, family_id, transaction_id, expense, amount, zero, date).await?;
            insert_entry(conn, family_id, transaction_id, wallet, zero, amount, date).await?;
        }
        "transfer" => {
            let dest = transfer_wallet_id.ok_or_else(|| AppError::BadRequest("transfer_wallet_id required".into()))?;
            if dest == wallet_id {
                return Err(AppError::BadRequest("cannot transfer to the same wallet".into()));
            }
            let from = wallet_account(conn, family_id, wallet_id).await?;
            let to = wallet_account(conn, family_id, dest).await?;
            insert_entry(conn, family_id, transaction_id, to, amount, zero, date).await?;
            insert_entry(conn, family_id, transaction_id, from, zero, amount, date).await?;
        }
        "adjustment" => {
            let wallet = wallet_account(conn, family_id, wallet_id).await?;
            let equity = ensure_account(conn, family_id, EQUITY_ADJUST, "Penyesuaian Saldo", "equity", None).await?;
            if amount > zero {
                insert_entry(conn, family_id, transaction_id, wallet, amount, zero, date).await?;
                insert_entry(conn, family_id, transaction_id, equity, zero, amount, date).await?;
            } else {
                let abs = -amount;
                insert_entry(conn, family_id, transaction_id, equity, abs, zero, date).await?;
                insert_entry(conn, family_id, transaction_id, wallet, zero, abs, date).await?;
            }
        }
        "reversal" => return Err(AppError::BadRequest("reversal entries are mirrored, not posted".into())),
        other => return Err(AppError::BadRequest(format!("unsupported transaction type: {other}"))),
    }
    Ok(())
}
