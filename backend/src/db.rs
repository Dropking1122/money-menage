use sqlx::postgres::{PgPoolOptions};
use sqlx::PgPool;

use crate::auth::hash_password;
use crate::config::Config;
use crate::error::{AppError, AppResult};

pub async fn connect(cfg: &Config) -> AppResult<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(&cfg.database_url)
        .await
        .map_err(|e| AppError::Internal(format!("db connect: {e}")))?;
    Ok(pool)
}

pub async fn migrate(pool: &PgPool) -> AppResult<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .map_err(|e| AppError::Internal(format!("migrate: {e}")))?;
    Ok(())
}

/// Creates the single administrator account and default family when missing.
/// Returns the generated password when one was created (printed once to stdout).
pub async fn bootstrap(pool: &PgPool, email: &str, password: Option<&str>) -> AppResult<()> {
    let existing: Option<uuid::Uuid> = sqlx::query_scalar("select id from users limit 1")
        .fetch_optional(pool)
        .await?;

    let family_id: uuid::Uuid = match sqlx::query_scalar("select id from families limit 1")
        .fetch_optional(pool)
        .await?
    {
        Some(id) => id,
        None => sqlx::query_scalar(
            "insert into families (name, currency, timezone) values ('Keluarga', 'IDR', 'Asia/Jakarta') returning id",
        )
        .fetch_one(pool)
        .await?,
    };

    sqlx::query("insert into settings (family_id) values ($1) on conflict do nothing")
        .bind(family_id)
        .execute(pool)
        .await?;

    if existing.is_none() {
        let generated = password.map(|p| p.to_string()).unwrap_or_else(|| {
            use rand::RngCore;
            let mut b = [0u8; 12];
            rand::thread_rng().fill_bytes(&mut b);
            hex::encode(b)
        });
        let hash = hash_password(&generated)?;
        sqlx::query("insert into users (email, password_hash) values ($1, $2)")
            .bind(email.to_lowercase())
            .bind(hash)
            .execute(pool)
            .await?;
        tracing::info!("administrator created: {email}");
        if password.is_none() {
            println!("GENERATED_ADMIN_PASSWORD={generated}");
        }
    }

    // default categories (family may rename or add more)
    let income = ["Gaji", "Bonus", "Usaha", "Hadiah", "Pemasukan Lain"];
    let expense = [
        "Belanja",
        "Listrik",
        "Air",
        "Internet",
        "Transportasi",
        "Pendidikan",
        "Kesehatan",
        "Rumah Tangga",
        "Pengeluaran Lain",
    ];
    for name in income {
        sqlx::query("insert into transaction_categories (family_id, name, kind) values ($1,$2,'income') on conflict do nothing")
            .bind(family_id)
            .bind(name)
            .execute(pool)
            .await?;
    }
    for name in expense {
        sqlx::query("insert into transaction_categories (family_id, name, kind) values ($1,$2,'expense') on conflict do nothing")
            .bind(family_id)
            .bind(name)
            .execute(pool)
            .await?;
    }
    Ok(())
}
