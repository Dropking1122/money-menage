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
pub const OLDEST_SUPPORTED_VERSION: i32 = 1;

/// Semua tabel per-family yang disertakan backup (format v1).
pub const BACKUP_TABLES: &[&str] = &[
    "families", "family_members", "transaction_categories", "wallets", "ledger_accounts",
    "transactions", "ledger_entries", "savings_goals", "goal_allocations",
    "recurring_transactions", "recurring_executions", "bills", "bill_payments",
    "attachments", "settings", "activity_logs",
];

/// Migrasi data backup dari versi lama ke `BACKUP_FORMAT_VERSION`.
/// v1: normalisasi — pastikan semua tabel ada sebagai array (backup lama bisa
/// tidak punya tabel yang baru ditambahkan; restore menganggapnya kosong).
fn migrate_backup(mut data: Value, from: i32) -> AppResult<Value> {
    if !(OLDEST_SUPPORTED_VERSION..=BACKUP_FORMAT_VERSION).contains(&from) {
        return Err(AppError::Conflict(format!(
            "unsupported backup format version {from} (supported {OLDEST_SUPPORTED_VERSION}..={BACKUP_FORMAT_VERSION})"
        )));
    }
    let obj = data
        .as_object_mut()
        .ok_or_else(|| AppError::Conflict("backup data.json must be an object".into()))?;
    let mut v = from;
    while v < BACKUP_FORMAT_VERSION {
        // Ruang migrasi bertahap: v1 -> v2 nanti diterapkan di sini.
        v += 1;
    }
    for table in BACKUP_TABLES {
        obj.entry((*table).to_string()).or_insert_with(|| json!([]));
    }
    Ok(data)
}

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
        "attachments",
        "activity_logs",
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

/// Tulis file backup (data.json + manifest.json) dan kembalikan path, checksum, manifest.
async fn build_backup_file(
    cfg: &crate::config::Config,
    pool: &sqlx::PgPool,
    family_id: Uuid,
    backup_id: Uuid,
) -> AppResult<(String, String, Value)> {
    let data = dump(pool, family_id).await?;
    let family_name: String = sqlx::query_scalar("select name from families where id = $1")
        .bind(family_id)
        .fetch_one(pool)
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
    Ok((path, checksum, manifest))
}

pub async fn cleanup(state: &AppState) {
    let expired: Vec<(Uuid, Option<String>)> = sqlx::query_as(
        "select id, file_path from backup_records where (expires_at is not null and expires_at < now())
           or status in ('completed','failed','expired') and created_at < now() - interval '30 days'",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();
    for (id, path) in expired {
        if let Some(p) = path {
            let _ = tokio::fs::remove_file(p).await;
        }
        let _ = sqlx::query("delete from backup_records where id = $1")
            .bind(id)
            .execute(&state.pool)
            .await;
    }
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
            let (path, checksum, manifest) = build_backup_file(&cfg, &pool, family_id, backup_id).await?;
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
    let row: Option<(String, Option<String>, Option<DateTime<Utc>>)> = sqlx::query_as(
        "select status, file_path, expires_at from backup_records where id = $1 and family_id = $2",
    )
    .bind(id)
    .bind(user.family_id)
    .fetch_optional(&state.pool)
    .await?;
    let (status, path, expires_at) =
        row.ok_or_else(|| AppError::NotFound("backup not found".into()))?;
    if status != "completed" {
        return Err(AppError::Conflict(format!("backup is {status}")));
    }
    if expires_at.is_some_and(|e| e < Utc::now()) {
        return Err(AppError::NotFound("backup file expired or missing".into()));
    }
    let path = path.ok_or_else(|| AppError::NotFound("file missing".into()))?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("backup file expired or missing".into()))?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "backup.download", "backup", Some(id), json!({})).await;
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
    let version_ok = (OLDEST_SUPPORTED_VERSION..=BACKUP_FORMAT_VERSION).contains(&version);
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
    if !(OLDEST_SUPPORTED_VERSION..=BACKUP_FORMAT_VERSION).contains(&version) {
        return Err(AppError::Conflict(format!(
            "unsupported backup format version {version} (supported {OLDEST_SUPPORTED_VERSION}..={BACKUP_FORMAT_VERSION})"
        )));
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

    let data = migrate_backup(data, version)?;

    // Safety backup sebelum menimpa data: dibuat sinkron, restore dibatalkan bila gagal.
    let safety_id: Uuid = sqlx::query_scalar(
        "insert into backup_records (family_id, format_version) values ($1,$2) returning id",
    )
    .bind(user.family_id)
    .bind(BACKUP_FORMAT_VERSION)
    .fetch_one(&state.pool)
    .await?;
    sqlx::query("update backup_records set status = 'processing' where id = $1")
        .bind(safety_id)
        .execute(&state.pool)
        .await?;
    let (spath, schecksum, smanifest) =
        build_backup_file(&state.cfg, &state.pool, user.family_id, safety_id).await?;
    sqlx::query(
        "update backup_records set status = 'completed', file_path = $1, checksum = $2,
            manifest = $3, completed_at = now(), expires_at = now() + interval '30 days' where id = $4",
    )
    .bind(&spath)
    .bind(&schecksum)
    .bind(&smanifest)
    .bind(safety_id)
    .execute(&state.pool)
    .await?;

    let mut tx = state.pool.begin().await?;
    sqlx::query("set local menage.restore = 'on'").execute(&mut *tx).await?;

    for sql in [
        "delete from attachments where family_id = $1",
        "delete from bill_payments where bill_id in (select id from bills where family_id = $1)",
        "delete from bills where family_id = $1",
        "delete from recurring_executions where recurring_id in (select id from recurring_transactions where family_id = $1)",
        "delete from recurring_transactions where family_id = $1",
        "delete from goal_allocations where family_id = $1",
        "delete from ledger_entries where family_id = $1",
        "delete from transactions where family_id = $1",
        "delete from ledger_accounts where family_id = $1",
        "delete from savings_goals where family_id = $1",
        "delete from wallets where family_id = $1",
        "delete from transaction_categories where family_id = $1",
        "delete from family_members where family_id = $1",
        "delete from settings where family_id = $1",
        "delete from activity_logs where family_id = $1",
    ] {
        sqlx::query(sql).bind(user.family_id).execute(&mut *tx).await?;
    }

    if let Some(fam) = data.get("families").and_then(|v| v.as_array()).and_then(|a| a.first()) {
        sqlx::query("update families set name = $1, currency = $2, timezone = $3, settings = $4, updated_at = now() where id = $5")
            .bind(fam.get("name").and_then(|v| v.as_str()))
            .bind(fam.get("currency").and_then(|v| v.as_str()))
            .bind(fam.get("timezone").and_then(|v| v.as_str()))
            .bind(fam.get("settings").cloned().unwrap_or_else(|| json!({})))
            .bind(user.family_id)
            .execute(&mut *tx)
            .await?;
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
        ("attachments", "attachments"),
        ("settings", "settings"),
        ("activity_logs", "activity_logs"),
    ] {
        let mut rows = data.get(key).cloned().unwrap_or_else(|| json!([]));
        if let Some(arr) = rows.as_array_mut() {
            for row in arr.iter_mut() {
                if let Some(obj) = row.as_object_mut() {
                    obj.insert("family_id".into(), json!(user.family_id));
                }
            }
        }
        let sql = format!("insert into {table} select * from json_populate_recordset(null::{table}, $1::json)");
        sqlx::query(&sql).bind(rows).execute(&mut *tx).await?;
    }

    let bad: i64 = sqlx::query_scalar(
        "select
           (select count(*) from transactions t join wallets w on w.id = t.wallet_id where t.family_id = $1 and w.family_id <> $1)
         + (select count(*) from transactions t join wallets w on w.id = t.transfer_wallet_id where t.family_id = $1 and w.family_id <> $1)
         + (select count(*) from ledger_entries e join transactions t on t.id = e.transaction_id where e.family_id = $1 and t.family_id <> $1)
         + (select count(*) from bills b join wallets w on w.id = b.wallet_id where b.family_id = $1 and w.family_id <> $1)
         + (select count(*) from goal_allocations g join savings_goals s on s.id = g.goal_id where g.family_id = $1 and s.family_id <> $1)",
    )
    .bind(user.family_id)
    .fetch_one(&mut *tx)
    .await?;
    if bad > 0 {
        return Err(AppError::Conflict("backup references data outside this family".into()));
    }
    // Ledger hasil restore harus seimbang per transaksi.
    let unbalanced: i64 = sqlx::query_scalar(
        "select count(*) from (
             select transaction_id from ledger_entries where family_id = $1
             group by transaction_id having sum(debit) <> sum(credit)
         ) x",
    )
    .bind(user.family_id)
    .fetch_one(&mut *tx)
    .await?;
    if unbalanced > 0 {
        return Err(AppError::Conflict("backup ledger is unbalanced".into()));
    }

    tx.commit().await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "backup.restore", "backup", Some(id), json!({"safety_backup_id": safety_id})).await;
    Ok(Json(json!({"ok": true, "restored_from": id, "safety_backup_id": safety_id})))
}

#[cfg(test)]
mod tests {
    use super::{migrate_backup, BACKUP_FORMAT_VERSION, BACKUP_TABLES};

    #[test]
    fn migration_pads_missing_tables() {
        let out = migrate_backup(serde_json::json!({"families": [], "wallets": [{"id": "x"}]}), 1).unwrap();
        for t in BACKUP_TABLES {
            assert!(out.get(*t).and_then(|v| v.as_array()).is_some(), "missing {t}");
        }
        assert_eq!(out["wallets"][0]["id"], "x");
        assert!(out.get("attachments").unwrap().as_array().unwrap().is_empty());
    }

    #[test]
    fn migration_rejects_unknown_versions() {
        assert!(migrate_backup(serde_json::json!({}), BACKUP_FORMAT_VERSION + 1).is_err());
        assert!(migrate_backup(serde_json::json!({}), 0).is_err());
        assert!(migrate_backup(serde_json::json!([]), 1).is_err());
    }
}