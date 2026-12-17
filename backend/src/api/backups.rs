use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};

pub const BACKUP_FORMAT_VERSION: i32 = 1;

#[derive(Serialize, sqlx::FromRow)]
pub struct BackupRecord {
    pub id: Uuid,
    pub status: String,
    pub checksum: Option<String>,
    pub manifest: Value,
    pub format_version: i32,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

async fn dump(pool: &sqlx::PgPool, family_id: Uuid) -> AppResult<Value> {
    let mut data = serde_json::Map::new();
    let q = |sql: String| async move {
        let v: Value = sqlx::query_scalar(&sql)
            .bind(family_id)
            .fetch_one(pool)
            .await?;
        Ok::<Value, sqlx::Error>(v)
    };

    data.insert(
        "families".into(),
        q("select coalesce(json_agg(row_to_json(t)), '[]'::json) from (select * from families where id = $1) t".into()).await?,
    );
    data.insert(
        "settings".into(),
        q("select coalesce(json_agg(row_to_json(t)), '[]'::json) from (select * from settings where family_id = $1) t".into()).await?,
    );
    for table in [
        "family_members",
        "wallets",
        "transaction_categories",
        "transactions",
        "ledger_accounts",
        "ledger_entries",
        "savings_goals",
        "goal_allocations",
        "recurring_transactions",
        "bills",
    ] {
        data.insert(
            table.into(),
            q(format!(
                "select coalesce(json_agg(row_to_json(t)), '[]'::json) from (select * from {table} where family_id = $1) t"
            ))
            .await?,
        );
    }
    data.insert(
        "recurring_executions".into(),
        q("select coalesce(json_agg(row_to_json(t)), '[]'::json) from (
              select e.* from recurring_executions e join recurring_transactions r on r.id = e.recurring_id
              where r.family_id = $1) t"
            .into())
        .await?,
    );
    data.insert(
        "bill_payments".into(),
        q("select coalesce(json_agg(row_to_json(t)), '[]'::json) from (
              select p.* from bill_payments p join bills b on b.id = p.bill_id where b.family_id = $1) t"
            .into())
        .await?,
    );
    Ok(Value::Object(data))
}

pub async fn create(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<BackupRecord>> {
    if crate::auth::rate_limited(&state, &format!("backup:{}", user.user_id), 3) {
        return Err(AppError::RateLimited);
    }
    let record = sqlx::query_as::<_, BackupRecord>(
        "insert into backup_records (family_id, format_version) values ($1,$2)
         returning id, status, checksum, manifest, format_version, error, created_at, completed_at, expires_at",
    )
    .bind(user.family_id)
    .bind(BACKUP_FORMAT_VERSION)
    .fetch_one(&state.pool)
    .await?;

    let pool = state.pool.clone();
    let cfg = state.cfg.clone();
    let family_id = user.family_id;
    let user_id = user.user_id;
    let backup_id = record.id;

    tokio::spawn(async move {
        let result = async {
            sqlx::query("update backup_records set status = 'processing' where id = $1")
                .bind(backup_id)
                .execute(&pool)
                .await?;
            let data = dump(&pool, family_id).await?;
            let family_name: String = sqlx::query_scalar("select name from families where id = $1")
                .bind(family_id)
                .fetch_one(&pool)
                .await?;
            let manifest = json!({
                "format_version": BACKUP_FORMAT_VERSION,
                "created_at": Utc::now().to_rfc3339(),
                "family_id": family_id,
                "family_name": family_name,
                "attachments_included": false,
                "counts": data.as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), json!(v.as_array().map(|a| a.len()).unwrap_or(0)))).collect::<serde_json::Map<String, Value>>()).unwrap_or_default()
            });

            tokio::fs::create_dir_all(cfg.backups()).await.ok();
            let path = format!("{}/{backup_id}.zip", cfg.backups());
            let file = std::fs::File::create(&path).map_err(|e| AppError::Internal(e.to_string()))?;
            let mut zip = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            use std::io::Write;
            zip.start_file("manifest.json", opts).map_err(|e| AppError::Internal(e.to_string()))?;
            zip.write_all(
                serde_json::to_string_pretty(&manifest)
                    .map_err(|e| AppError::Internal(e.to_string()))?
                    .as_bytes(),
            )
            .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.start_file("data.json", opts).map_err(|e| AppError::Internal(e.to_string()))?;
            zip.write_all(
                serde_json::to_string(&data)
                    .map_err(|e| AppError::Internal(e.to_string()))?
                    .as_bytes(),
            )
            .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.finish().map_err(|e| AppError::Internal(e.to_string()))?;

            let bytes = tokio::fs::read(&path).await.map_err(|e| AppError::Internal(e.to_string()))?;
            let checksum = hex::encode(Sha256::digest(&bytes));
            sqlx::query(
                "update backup_records set status = 'completed', file_path = $1, checksum = $2,
                    manifest = $3, completed_at = now(), expires_at = now() + interval '30 days' where id = $4",
            )
            .bind(&path)
            .bind(&checksum)
            .bind(&manifest)
            .bind(backup_id)
            .execute(&pool)
            .await?;
            Ok::<(), AppError>(())
        }
        .await;
        if let Err(e) = result {
            sqlx::query("update backup_records set status = 'failed', error = $1 where id = $2")
                .bind(format!("{e:?}"))
                .bind(backup_id)
                .execute(&pool)
                .await
                .ok();
        }
        crate::activity::log(&pool, family_id, user_id, "backup.create", "backup", Some(backup_id), json!({})).await;
    });

    Ok(Json(record))
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<BackupRecord>>> {
    let rows = sqlx::query_as::<_, BackupRecord>(
        "select id, status, checksum, manifest, format_version, error, created_at, completed_at, expires_at
         from backup_records where family_id = $1 order by created_at desc limit 50",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<BackupRecord>> {
    let row = sqlx::query_as::<_, BackupRecord>(
        "select id, status, checksum, manifest, format_version, error, created_at, completed_at, expires_at
         from backup_records where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("backup not found".into()))?;
    Ok(Json(row))
}

pub async fn download(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Response> {
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "select status, file_path from backup_records where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?;
    let (status, path) = row.ok_or_else(|| AppError::NotFound("backup not found".into()))?;
    if status != "completed" {
        return Err(AppError::Conflict(format!("backup is {status}")));
    }
    let path = path.ok_or_else(|| AppError::NotFound("file missing".into()))?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("backup file expired or missing".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"menage-backup-{id}.zip\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

pub async fn validate(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let row: Option<(Option<String>, Option<String>, i32)> = sqlx::query_as(
        "select file_path, checksum, format_version from backup_records where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?;
    let (path, checksum, version) = row.ok_or_else(|| AppError::NotFound("backup not found".into()))?;
    let path = path.ok_or_else(|| AppError::NotFound("backup file missing".into()))?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("backup file missing".into()))?;
    let actual = hex::encode(Sha256::digest(&bytes));
    let checksum_ok = checksum.as_deref() == Some(actual.as_str());
    let version_ok = version == BACKUP_FORMAT_VERSION;
    Ok(Json(json!({
        "checksum_ok": checksum_ok,
        "version_ok": version_ok,
        "format_version": version,
        "supported_version": BACKUP_FORMAT_VERSION,
        "checksum": actual
    })))
}

#[derive(Deserialize)]
pub struct RestoreInput {
    pub confirm: bool,
    pub checksum: String,
}

pub async fn restore(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<RestoreInput>,
) -> AppResult<Json<Value>> {
    if !input.confirm {
        return Err(AppError::BadRequest("restore requires confirm: true".into()));
    }
    let row: Option<(Option<String>, Option<String>, i32)> = sqlx::query_as(
        "select file_path, checksum, format_version from backup_records where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?;
    let (path, checksum, version) = row.ok_or_else(|| AppError::NotFound("backup not found".into()))?;
    if version != BACKUP_FORMAT_VERSION {
        return Err(AppError::Conflict("unsupported backup format version".into()));
    }
    let path = path.ok_or_else(|| AppError::NotFound("backup file missing".into()))?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("backup file missing".into()))?;
    let actual = hex::encode(Sha256::digest(&bytes));
    if checksum.as_deref() != Some(actual.as_str()) || input.checksum != actual {
        return Err(AppError::Conflict("checksum mismatch; backup is corrupted".into()));
    }

    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| AppError::Conflict(format!("invalid zip: {e}")))?;
    let data: Value = {
        use std::io::Read;
        let mut file = archive
            .by_name("data.json")
            .map_err(|_| AppError::Conflict("data.json missing from backup".into()))?;
        let mut buffer = String::new();
        file.read_to_string(&mut buffer).map_err(|e| AppError::Internal(e.to_string()))?;
        serde_json::from_str(&buffer).map_err(|e| AppError::Conflict(format!("invalid data.json: {e}")))?
    };

    let mut tx = state.pool.begin().await?;
    sqlx::query("set local menage.restore = 'on'").execute(&mut *tx).await?;

    for table in [
        "attachments",
        "bill_payments",
        "bills",
        "recurring_executions",
        "recurring_transactions",
        "goal_allocations",
        "savings_goals",
        "ledger_entries",
        "transactions",
        "ledger_accounts",
        "wallets",
        "transaction_categories",
        "family_members",
        "settings",
    ] {
        let sql = format!("delete from {table} where family_id = $1");
        sqlx::query(&sql).bind(user.family_id).execute(&mut *tx).await?;
    }

    for (table, key) in [
        ("family_members", "family_members"),
        ("transaction_categories", "transaction_categories"),
        ("wallets", "wallets"),
        ("ledger_accounts", "ledger_accounts"),
        ("transactions", "transactions"),
        ("ledger_entries", "ledger_entries"),
        ("savings_goals", "savings_goals"),
        ("goal_allocations", "goal_allocations"),
        ("recurring_transactions", "recurring_transactions"),
        ("recurring_executions", "recurring_executions"),
        ("bills", "bills"),
        ("bill_payments", "bill_payments"),
        ("settings", "settings"),
    ] {
        let rows = data.get(key).cloned().unwrap_or_else(|| json!([]));
        let sql = format!("insert into {table} select * from json_populate_recordset(null::{table}, $1)");
        sqlx::query(&sql).bind(rows).execute(&mut *tx).await?;
    }

    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "backup.restore", "backup", Some(id), json!({})).await;
    Ok(Json(json!({"ok": true, "restored_from": id})))
}
