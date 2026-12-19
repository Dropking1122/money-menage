use std::net::SocketAddr;

use axum::extract::DefaultBodyLimit;
use axum::Router;
use axum::routing::{get, post, put};
use tower_http::trace::TraceLayer;

mod activity;
mod api;
mod auth;
mod config;
mod db;
mod error;
mod exporters;
mod ledger;
mod tz;

use auth::AppState;

async fn health() -> &'static str {
    "ok"
}

pub async fn run() {
    tracing_subscriber::fmt::init();
    let _ = dotenvy::dotenv();
    let cfg = config::Config::from_env();
    let pool = db::connect(&cfg).await.expect("database connection failed");
    db::migrate(&pool).await.expect("migrations failed");
    db::bootstrap(&pool, "admin@menage.local", std::env::var("ADMIN_PASSWORD").ok().as_deref()).await
        .expect("bootstrap failed");
    // Job export/backup yang terputus saat restart tidak akan pernah lanjut: tandai failed.
    for q in [
        "update export_jobs set status = 'failed', error = 'interrupted by restart' where status = 'processing'",
        "update backup_records set status = 'failed', error = 'interrupted by restart' where status = 'processing'",
    ] {
        if let Err(e) = sqlx::query(q).execute(&pool).await {
            tracing::warn!("reconcile stuck jobs failed: {e}");
        }
    }
    let cfg = std::sync::Arc::new(cfg);
    tokio::fs::create_dir_all(cfg.data_dir.clone()).await.ok();
    tokio::fs::create_dir_all(cfg.uploads()).await.ok();
    tokio::fs::create_dir_all(cfg.exports()).await.ok();
    tokio::fs::create_dir_all(cfg.backups()).await.ok();

    let state = AppState {
        pool: pool.clone(),
        cfg: cfg.clone(),
        login_guard: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
    };

    let cleanup_task = {
        let state = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                api::exports::cleanup(&state).await;
                api::backups::cleanup(&state).await;
            }
        })
    };
    let recurring_task = {
        let pool = pool.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                match api::recurring::run_due(&pool, None).await {
                    Ok(n) if n > 0 => tracing::info!("recurring: posted {n}"),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("recurring run failed: {:?}", e),
                }
            }
        })
    };
    let push_task = {
        let state = state.clone();
        tokio::spawn(async move {
            // pengingat tagihan: cek tiap 5 menit (idempoten lewat bills.reminded_at)
            loop {
                api::push::notify_due(&state).await;
                tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            }
        })
    };
    let _ = (cleanup_task, recurring_task, push_task);

    let app = Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/me", get(auth::me))
        .route("/auth/password", put(auth::change_password))
        .route("/family", get(api::family::get).put(api::family::update))
        .route("/family/settings", get(api::family::settings).put(api::family::update_settings))
        .route(
            "/family/logo",
            post(api::family::upload_logo)
                .delete(api::family::delete_logo)
                .layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route("/logo", get(api::family::logo))
        .route("/icons/{name}", get(api::family::icon))
        .route("/favicon.ico", get(api::family::favicon))
        .route("/manifest.webmanifest", get(api::family::manifest))
        .route("/activity", get(api::family::activity))
        .route("/members", get(api::members::list).post(api::members::create))
        .route(
            "/members/{id}",
            get(api::members::get)
                .put(api::members::update)
                .delete(api::members::delete),
        )
        .route("/members/{id}/archive", post(api::members::archive))
        .route("/wallets", get(api::wallets::list).post(api::wallets::create))
        .route(
            "/wallets/{id}",
            get(api::wallets::get).put(api::wallets::update).delete(api::wallets::archive),
        )
        .route("/wallets/{id}/transactions", get(api::wallets::transactions))
        .route("/categories", get(api::categories::list).post(api::categories::create))
        .route(
            "/categories/{id}",
            put(api::categories::update).delete(api::categories::delete),
        )
        .route("/transactions", get(api::transactions::list).post(api::transactions::create))
        .route(
            "/transactions/{id}",
            get(api::transactions::get).put(api::transactions::update),
        )
        .route("/transactions/{id}/post", post(api::transactions::post_tx))
        .route("/transactions/{id}/reverse", post(api::transactions::reverse))
        .route("/transactions/{id}/replace", post(api::transactions::replace))
        .route(
            "/transactions/{id}/attachments",
            post(api::transactions::upload).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/attachments/{id}",
            get(api::transactions::download_attachment),
        )
        .route("/goals", get(api::goals::list).post(api::goals::create))
        .route("/goals/{id}", get(api::goals::get).put(api::goals::update))
        .route("/goals/{id}/allocate", post(api::goals::allocate))
        .route("/goals/{goal_id}/allocations/{alloc_id}/release", post(api::goals::release))
        .route("/goals/{id}/progress", get(api::goals::progress))
        .route("/bills", get(api::bills::list).post(api::bills::create))
        .route("/bills/{id}", put(api::bills::update).delete(api::bills::delete))
        .route("/bills/{id}/pay", post(api::bills::pay))
        .route("/recurring", get(api::recurring::list).post(api::recurring::create))
        .route("/recurring/{id}", put(api::recurring::update))
        .route("/recurring/run", post(api::recurring::run_now))
        .route("/push/public-key", get(api::push::public_key))
        .route("/push/subscribe", post(api::push::subscribe))
        .route("/push/unsubscribe", post(api::push::unsubscribe))
        .route("/push/status", get(api::push::status))
        .route("/push/test", post(api::push::test_push))
        .route("/reports/people", get(api::reports::people))
        .route("/reports/overview", get(api::reports::overview))
        .route("/reports/summary", get(api::reports::summary))
        .route("/reports/cash-flow", get(api::reports::cash_flow))
        .route("/reports/expenses", get(api::reports::expenses))
        .route("/reports/income", get(api::reports::income))
        .route("/reports/wallets", get(api::reports::wallets))
        .route("/reports/members", get(api::reports::members))
        .route("/reports/reconciliation", get(api::reports::reconciliation))
        .route("/reports/savings", get(api::reports::savings))
        .route("/reports/charts", get(api::reports::charts))
        .route("/reports/recent-transactions", get(api::reports::recent_transactions))
        .route("/exports", get(api::exports::list).post(api::exports::create))
        .route("/exports/{id}", get(api::exports::get))
        .route("/exports/{id}/download", get(api::exports::download))
        .route("/backups", get(api::backups::list).post(api::backups::create))
        .route("/backups/{id}", get(api::backups::get))
        .route("/backups/{id}/download", get(api::backups::download))
        .route("/backups/{id}/validate", post(api::backups::validate))
        .route("/backups/{id}/restore", post(api::backups::restore))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .fallback(|| async { (axum::http::StatusCode::NOT_FOUND, "not found") });

    let addr: SocketAddr = cfg.bind.parse().unwrap();
    tracing::info!("menage-money backend listening on {addr}");
    let app = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
    axum::serve(
        tokio::net::TcpListener::bind(&addr).await.expect("bind failed"),
        app,
    )
    .await
    .expect("server failed");
}

#[tokio::main]
async fn main() {
    run().await;
}
