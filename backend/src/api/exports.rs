use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum::http::header;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};
use crate::exporters::{self, Cell, Table};

#[derive(Serialize, sqlx::FromRow)]
pub struct ExportJob {
    pub id: Uuid,
    pub kind: String,
    pub format: String,
    pub status: String,
    pub filters: Value,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize, Clone, Default)]
pub struct Filters {
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub wallet_id: Option<Uuid>,
    pub member_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    #[serde(rename = "type")]
    pub tx_type: Option<String>,
    pub status: Option<String>,
    pub goal_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct ExportInput {
    pub kind: String,
    pub format: String,
    #[serde(default)]
    pub filters: Filters,
}

async fn tx_table(pool: &sqlx::PgPool, family_id: Uuid, f: &Filters, title: &str) -> AppResult<Table> {
    let rows: Vec<(NaiveDate, String, String, Option<String>, Option<String>, Option<String>, Decimal, String)> =
        sqlx::query_as(
            "select t.transaction_date, t.transaction_type, w.name, c.name, m.name, t.description, t.amount, t.status
             from transactions t
             join wallets w on w.id = t.wallet_id
             left join transaction_categories c on c.id = t.category_id
             left join family_members m on m.id = t.member_id
             where t.family_id = $1
               and ($2::date is null or t.transaction_date >= $2)
               and ($3::date is null or t.transaction_date <= $3)
               and ($4::uuid is null or t.wallet_id = $4 or t.transfer_wallet_id = $4)
               and ($5::uuid is null or t.member_id = $5)
               and ($6::uuid is null or t.category_id = $6)
               and ($7::text is null or t.transaction_type = $7)
               and ($8::text is null or t.status = $8)
             order by t.transaction_date desc, t.created_at desc",
        )
        .bind(family_id)
        .bind(f.start)
        .bind(f.end)
        .bind(f.wallet_id)
        .bind(f.member_id)
        .bind(f.category_id)
        .bind(f.tx_type.clone())
        .bind(f.status.clone())
        .fetch_all(pool)
        .await?;

    let mut table = Table::new(title, &["Tanggal", "Jenis", "Dompet", "Kategori", "Anggota", "Keterangan", "Nominal", "Status"]);
    let mut total = Decimal::ZERO;
    for r in rows {
        total += r.6;
        table.push(vec![
            Cell::Text(r.0.to_string()),
            Cell::Text(r.1),
            Cell::Text(r.2),
            Cell::Text(r.3.unwrap_or_default()),
            Cell::Text(r.4.unwrap_or_default()),
            Cell::Text(r.5.unwrap_or_default()),
            Cell::Num(r.6),
            Cell::Text(r.7),
        ]);
    }
    table.total = Some(("Total".into(), total));
    Ok(table)
}

async fn wallets_table(pool: &sqlx::PgPool, family_id: Uuid) -> AppResult<Table> {
    let rows: Vec<(String, String, Option<String>, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select w.name, w.type, m.name,
            coalesce((select sum(e.debit - e.credit) from ledger_entries e join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0),
            coalesce((select sum(ga.amount) from goal_allocations ga where ga.wallet_id = w.id and ga.status = 'active'), 0),
            coalesce((select sum(e.debit - e.credit) from ledger_entries e join ledger_accounts a on a.id = e.account_id where a.wallet_id = w.id), 0)
         from wallets w left join family_members m on m.id = w.owner_member_id
         where w.family_id = $1 order by w.name",
    )
    .bind(family_id)
    .fetch_all(pool)
    .await?;
    let mut table = Table::new("Wallets", &["Dompet", "Tipe", "Pemilik", "Saldo", "Dialokasikan", "Saldo Bebas"]);
    let mut total = Decimal::ZERO;
    for r in rows {
        let free = r.3 - r.4;
        total += free;
        table.push(vec![
            Cell::Text(r.0),
            Cell::Text(r.1),
            Cell::Text(r.2.unwrap_or_else(|| "-".into())),
            Cell::Num(r.3),
            Cell::Num(r.4),
            Cell::Num(free),
        ]);
    }
    table.total = Some(("Total saldo bebas".into(), total));
    Ok(table)
}

async fn members_table(pool: &sqlx::PgPool, family_id: Uuid) -> AppResult<Table> {
    let rows: Vec<(String, Option<String>, Option<NaiveDate>, bool)> = sqlx::query_as(
        "select name, relationship, birth_date, is_active from family_members where family_id = $1 order by name",
    )
    .bind(family_id)
    .fetch_all(pool)
    .await?;
    let mut table = Table::new("Members", &["Nama", "Hubungan", "Tanggal Lahir", "Status"]);
    for r in rows {
        table.push(vec![
            Cell::Text(r.0),
            Cell::Text(r.1.unwrap_or_default()),
            Cell::Text(r.2.map(|d| d.to_string()).unwrap_or_default()),
            Cell::Text(if r.3 { "aktif".into() } else { "arsip".into() }),
        ]);
    }
    Ok(table)
}

async fn goals_table(pool: &sqlx::PgPool, family_id: Uuid) -> AppResult<Table> {
    let rows: Vec<(String, Decimal, Decimal, Option<NaiveDate>, String)> = sqlx::query_as(
        "select g.name, g.target_amount,
            coalesce((select sum(a.amount) from goal_allocations a where a.goal_id = g.id and a.status = 'active'), 0),
            g.target_date, g.status
         from savings_goals g where g.family_id = $1 order by g.created_at desc",
    )
    .bind(family_id)
    .fetch_all(pool)
    .await?;
    let mut table = Table::new("Goals", &["Target", "Nilai Target", "Dialokasikan", "Target Tanggal", "Status"]);
    for r in rows {
        table.push(vec![
            Cell::Text(r.0),
            Cell::Num(r.1),
            Cell::Num(r.2),
            Cell::Text(r.3.map(|d| d.to_string()).unwrap_or_default()),
            Cell::Text(r.4),
        ]);
    }
    Ok(table)
}

async fn allocations_table(pool: &sqlx::PgPool, family_id: Uuid, goal_id: Option<Uuid>) -> AppResult<Table> {
    let rows: Vec<(String, String, Decimal, String, DateTime<Utc>)> = sqlx::query_as(
        "select g.name, w.name, a.amount, a.status, a.created_at
         from goal_allocations a join savings_goals g on g.id = a.goal_id join wallets w on w.id = a.wallet_id
         where a.family_id = $1 and ($2::uuid is null or a.goal_id = $2) order by a.created_at desc",
    )
    .bind(family_id)
    .bind(goal_id)
    .fetch_all(pool)
    .await?;
    let mut table = Table::new("Goal Allocations", &["Target", "Dompet", "Nominal", "Status", "Dibuat"]);
    for r in rows {
        table.push(vec![
            Cell::Text(r.0),
            Cell::Text(r.1),
            Cell::Num(r.2),
            Cell::Text(r.3),
            Cell::Text(r.4.format("%Y-%m-%d %H:%M").to_string()),
        ]);
    }
    Ok(table)
}

async fn summary_table(pool: &sqlx::PgPool, family_id: Uuid, f: &Filters) -> AppResult<Table> {
    // Definisi sama dengan reports::summary: transaksi posted/reversed, baris reversal mengurangi jenis aslinya.
    let mut income = Decimal::ZERO;
    let mut expense = Decimal::ZERO;
    for kind in ["income", "expense"] {
        let v: Decimal = sqlx::query_scalar(
            "select coalesce(sum(case
                 when t.transaction_type = $2 then t.amount
                 when t.transaction_type = 'reversal' and o.transaction_type = $2 then -t.amount
                 else 0 end), 0)
             from transactions t
             left join transactions o on o.id = t.reversal_of
             left join wallets w on w.id = t.wallet_id
             where t.family_id = $1 and t.status in ('posted','reversed')
               and t.transaction_type in ($2, 'reversal')
               and ($3::date is null or t.transaction_date >= $3)
               and ($4::date is null or t.transaction_date <= $4)
               and ($5::uuid is null or t.wallet_id = $5)
               and ($6::uuid is null or coalesce(t.member_id, w.owner_member_id) = $6)
               and ($7::uuid is null or t.category_id = $7)",
        )
        .bind(family_id)
        .bind(kind)
        .bind(f.start)
        .bind(f.end)
        .bind(f.wallet_id)
        .bind(f.member_id)
        .bind(f.category_id)
        .fetch_one(pool)
        .await?;
        if kind == "income" { income = v } else { expense = v }
    }
    let assets: Decimal = sqlx::query_scalar(
        "select coalesce(sum(e.debit - e.credit),0) from ledger_entries e
         join ledger_accounts a on a.id = e.account_id join wallets w on w.id = a.wallet_id where w.family_id = $1",
    )
    .bind(family_id).fetch_one(pool).await?;
    let mut table = Table::new("Summary", &["Metrik", "Nilai"]);
    let period = format!(
        "{} s/d {}",
        f.start.map(|d| d.to_string()).unwrap_or_else(|| "awal".into()),
        f.end.map(|d| d.to_string()).unwrap_or_else(|| "sekarang".into())
    );
    table.push(vec![Cell::Text("Periode".into()), Cell::Text(period)]);
    table.push(vec![Cell::Text("Pemasukan".into()), Cell::Num(income)]);
    table.push(vec![Cell::Text("Pengeluaran".into()), Cell::Num(expense)]);
    table.push(vec![Cell::Text("Selisih".into()), Cell::Num(income - expense)]);
    table.push(vec![Cell::Text("Total Aset".into()), Cell::Num(assets)]);
    Ok(table)
}

async fn build_tables(
    pool: &sqlx::PgPool,
    family_id: Uuid,
    kind: &str,
    f: &Filters,
) -> AppResult<Vec<Table>> {
    let tables = match kind {
        "income" => vec![tx_table(pool, family_id, &Filters { tx_type: Some("income".into()), ..f.clone() }, "Income").await?],
        "expenses" => vec![tx_table(pool, family_id, &Filters { tx_type: Some("expense".into()), ..f.clone() }, "Expenses").await?],
        "transfers" => vec![tx_table(pool, family_id, &Filters { tx_type: Some("transfer".into()), ..f.clone() }, "Transfers").await?],
        "wallets" => vec![wallets_table(pool, family_id).await?],
        "members" => vec![members_table(pool, family_id).await?],
        "goals" => vec![goals_table(pool, family_id).await?],
        "allocations" => vec![allocations_table(pool, family_id, f.goal_id).await?],
        "summary" | "monthly" | "annual" => vec![summary_table(pool, family_id, f).await?],
        "all" => vec![
            summary_table(pool, family_id, f).await?,
            tx_table(pool, family_id, f, "Transactions").await?,
            wallets_table(pool, family_id).await?,
            members_table(pool, family_id).await?,
            goals_table(pool, family_id).await?,
            allocations_table(pool, family_id, f.goal_id).await?,
        ],
        _ => vec![tx_table(pool, family_id, f, "Transactions").await?],
    };
    Ok(tables)
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<ExportInput>,
) -> AppResult<Json<ExportJob>> {
    if crate::auth::rate_limited(&state, &format!("export:{}", user.user_id), 6) {
        return Err(AppError::RateLimited);
    }
    if !matches!(input.format.as_str(), "xlsx" | "pdf" | "csv") {
        return Err(AppError::BadRequest("format must be xlsx, pdf or csv".into()));
    }
    let job = sqlx::query_as::<_, ExportJob>(
        "insert into export_jobs (family_id, kind, format, filters) values ($1,$2,$3,$4)
         returning id, kind, format, status, filters, error, created_at, completed_at, expires_at",
    )
    .bind(user.family_id)
    .bind(&input.kind)
    .bind(&input.format)
    .bind(serde_json::to_value(&input.filters).unwrap_or(json!({})))
    .fetch_one(&state.pool)
    .await?;

    let pool = state.pool.clone();
    let cfg = state.cfg.clone();
    let family_id = user.family_id;
    let user_id = user.user_id;
    let job_id = job.id;
    let kind = input.kind.clone();
    let format = input.format.clone();
    let filters = input.filters.clone();

    tokio::spawn(async move {
        let result = async {
            sqlx::query("update export_jobs set status = 'processing' where id = $1")
                .bind(job_id)
                .execute(&pool)
                .await?;
            let tables = build_tables(&pool, family_id, &kind, &filters).await?;
            tokio::fs::create_dir_all(cfg.exports()).await.ok();
            let path = format!("{}/{job_id}.{format}", cfg.exports());
            match format.as_str() {
                "xlsx" => exporters::write_xlsx(&path, &tables)?,
                "pdf" => exporters::write_pdf(
                    &path,
                    "Laporan Keuangan Keluarga",
                    &format!("Dibuat: {}", Utc::now().format("%Y-%m-%d %H:%M UTC")),
                    &tables,
                )?,
                _ => exporters::write_csv(&path, &tables[0])?,
            }
            sqlx::query(
                "update export_jobs set status = 'completed', file_path = $1, completed_at = now(), expires_at = now() + interval '24 hours' where id = $2",
            )
            .bind(&path)
            .bind(job_id)
            .execute(&pool)
            .await?;
            Ok::<(), crate::error::AppError>(())
        }
        .await;

        if let Err(e) = result {
            let msg = format!("{e:?}");
            sqlx::query("update export_jobs set status = 'failed', error = $1 where id = $2")
                .bind(msg)
                .bind(job_id)
                .execute(&pool)
                .await
                .ok();
        }
        crate::activity::log(
            &pool,
            family_id,
            user_id,
            "export.create",
            "export_job",
            Some(job_id),
            json!({"kind": kind, "format": format}),
        )
        .await;
    });

    Ok(Json(job))
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<ExportJob>>> {
    let rows = sqlx::query_as::<_, ExportJob>(
        "select id, kind, format, status, filters, error, created_at, completed_at, expires_at
         from export_jobs where family_id = $1 order by created_at desc limit 100",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<ExportJob>> {
    let job = sqlx::query_as::<_, ExportJob>(
        "select id, kind, format, status, filters, error, created_at, completed_at, expires_at
         from export_jobs where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("export not found".into()))?;
    Ok(Json(job))
}

pub async fn download(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Response> {
    let row: Option<(String, Option<String>, String, Option<DateTime<Utc>>)> =
        sqlx::query_as("select status, file_path, format, expires_at from export_jobs where id = $1 and family_id = $2")
            .bind(id)
            .bind(user.family_id)
            .fetch_optional(&state.pool)
            .await?;
    let (status, path, format, expires_at) =
        row.ok_or_else(|| AppError::NotFound("export not found".into()))?;
    if status != "completed" {
        return Err(AppError::Conflict(format!("export is {status}")));
    }
    if expires_at.is_some_and(|e| e < Utc::now()) {
        return Err(AppError::NotFound("export file expired or missing".into()));
    }
    let path = path.ok_or_else(|| AppError::NotFound("file missing".into()))?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("export file expired or missing".into()))?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "export.download", "export", Some(id), json!({"format": format})).await;
    let mime = match format.as_str() {
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pdf" => "application/pdf",
        _ => "text/csv; charset=utf-8",
    };
    Ok((
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"menage-{id}.{format}\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

pub async fn cleanup(state: &AppState) {
    let expired: Vec<(Uuid, Option<String>)> = sqlx::query_as(
        "select id, file_path from export_jobs where status = 'completed' and expires_at < now()",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();
    for (id, path) in expired {
        if let Some(p) = path {
            tokio::fs::remove_file(p).await.ok();
        }
        sqlx::query("update export_jobs set status = 'expired', file_path = null where id = $1")
            .bind(id)
            .execute(&state.pool)
            .await
            .ok();
    }
}

#[allow(dead_code)]
fn ttl() -> Duration {
    Duration::hours(24)
}