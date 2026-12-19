use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{FromRef, FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{Duration, Utc};
use rand::RngCore;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::config::Config;
use crate::error::{AppError, AppResult};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cfg: Arc<Config>,
    pub login_guard: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(e.to_string()))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|p| Argon2::default().verify_password(password.as_bytes(), &p).is_ok())
        .unwrap_or(false)
}

pub fn sha256_hex(input: &str) -> String {
    hex::encode(Sha256::digest(input.as_bytes()))
}

fn random_token() -> String {
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    hex::encode(buf)
}

#[derive(Clone)]
pub struct AuthUser {
    pub user_id: uuid::Uuid,
    pub family_id: uuid::Uuid,
    pub email: String,
    pub session_id: uuid::Uuid,
}

impl<S> FromRequestParts<S> for AuthUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let state = AppState::from_ref(state);
        let jar = CookieJar::from_request_parts(parts, state_ref(&state))
            .await
            .map_err(|_| AppError::Unauthorized)?;
        let token = jar
            .get("sid")
            .map(|c| c.value().to_string())
            .ok_or(AppError::Unauthorized)?;

        let row: Option<(uuid::Uuid, uuid::Uuid, uuid::Uuid, uuid::Uuid, String, String)> = sqlx::query_as(
            "select s.id, s.user_id, s.family_id, s.user_id as uid, u.email, s.csrf_hash
             from sessions s join users u on u.id = s.user_id
             where s.token_hash = $1 and s.revoked_at is null and s.expires_at > now()",
        )
        .bind(sha256_hex(&token))
        .fetch_optional(&state.pool)
        .await?;

        let (session_id, user_id, family_id, _, email, csrf_hash) = row.ok_or(AppError::Unauthorized)?;

        if !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
            let header = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .ok_or(AppError::Forbidden)?;
            if sha256_hex(header) != csrf_hash {
                return Err(AppError::Forbidden);
            }
        }

        Ok(AuthUser { user_id, family_id, email, session_id })
    }
}

fn state_ref(state: &AppState) -> &AppState {
    state
}

fn session_cookies(cfg: &Config, sid: &str, csrf: &str) -> (Cookie<'static>, Cookie<'static>) {
    let sid_cookie = Cookie::build(("sid", sid.to_string()))
        .path("/")
        .http_only(true)
        .secure(cfg.secure_cookies)
        .same_site(SameSite::Strict)
        .max_age(time::Duration::days(30))
        .build();
    let csrf_cookie = Cookie::build(("csrf", csrf.to_string()))
        .path("/")
        .http_only(false)
        .secure(cfg.secure_cookies)
        .same_site(SameSite::Strict)
        .max_age(time::Duration::days(30))
        .build();
    (sid_cookie, csrf_cookie)
}

async fn create_session(
    state: &AppState,
    user_id: uuid::Uuid,
    family_id: uuid::Uuid,
) -> AppResult<(String, String)> {
    let sid = random_token();
    let csrf = random_token();
    sqlx::query(
        "insert into sessions (user_id, family_id, token_hash, csrf_hash, expires_at)
         values ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(family_id)
    .bind(sha256_hex(&sid))
    .bind(sha256_hex(&csrf))
    .bind(Utc::now() + Duration::days(30))
    .execute(&state.pool)
    .await?;
    Ok((sid, csrf))
}

pub fn rate_limited(state: &AppState, key: &str, max: u32) -> bool {
    let mut guard = state.login_guard.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if guard.len() > 4096 {
        guard.retain(|_, (_, t)| now.duration_since(*t).as_secs() <= 60);
    }
    let entry = guard.entry(key.to_string()).or_insert((0, now));
    if now.duration_since(entry.1).as_secs() > 60 {
        *entry = (1, now);
        return false;
    }
    entry.0 += 1;
    entry.0 > max
}

#[derive(Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(input): Json<LoginInput>,
) -> AppResult<Response> {
    let ip = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .or_else(|| {
            headers
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit(',').next())
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
        })
        .unwrap_or("local")
        .to_string();
    if rate_limited(&state, &format!("{}:{}", ip, input.email.trim().to_lowercase()), 10) {
        return Ok((
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, "60")],
            Json(json!({"error":"too many attempts"})),
        )
            .into_response());
    }
    if input.email.trim().is_empty() || input.password.is_empty() {
        return Err(AppError::BadRequest("email and password required".into()));
    }
    let row: Option<(uuid::Uuid, String, uuid::Uuid)> = sqlx::query_as(
        "select u.id, u.password_hash,
                coalesce((select s.family_id from sessions s where s.user_id = u.id order by s.created_at desc limit 1),
                         (select id from families order by created_at limit 1))
         from users u where lower(u.email) = lower($1)",
    )
    .bind(input.email.trim())
    .fetch_optional(&state.pool)
    .await?;
    let (user_id, hash, family_id) = match row {
        Some(v) => v,
        None => {
            // Samakan biaya Argon2 agar waktu respons tidak membocorkan apakah email terdaftar.
            static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
            let hash = DUMMY.get_or_init(|| hash_password(&random_token()).unwrap_or_default());
            let _ = verify_password(&input.password, hash);
            return Err(AppError::Unauthorized);
        }
    };
    if !verify_password(&input.password, &hash) {
        return Err(AppError::Unauthorized);
    }
    let (sid, csrf) = create_session(&state, user_id, family_id).await?;
    let (sid_cookie, csrf_cookie) = session_cookies(&state.cfg, &sid, &csrf);
    sqlx::query("insert into activity_logs (family_id, user_id, action, entity_type) values ($1,$2,'login','session')")
        .bind(family_id)
        .bind(user_id)
        .execute(&state.pool)
        .await
        .ok();
    Ok((jar.add(sid_cookie).add(csrf_cookie), Json(json!({"email": input.email}))).into_response())
}

pub async fn logout(State(state): State<AppState>, user: AuthUser, jar: CookieJar) -> AppResult<Response> {
    sqlx::query("update sessions set revoked_at = now() where id = $1")
        .bind(user.session_id)
        .execute(&state.pool)
        .await?;
    sqlx::query("insert into activity_logs (family_id, user_id, action, entity_type) values ($1,$2,'logout','session')")
        .bind(user.family_id)
        .bind(user.user_id)
        .execute(&state.pool)
        .await
        .ok();
    let clear_sid = Cookie::build(("sid", ""))
        .path("/")
        .http_only(true)
        .secure(state.cfg.secure_cookies)
        .same_site(SameSite::Strict)
        .max_age(time::Duration::seconds(0))
        .build();
    let clear_csrf = Cookie::build(("csrf", ""))
        .path("/")
        .http_only(false)
        .secure(state.cfg.secure_cookies)
        .same_site(SameSite::Strict)
        .max_age(time::Duration::seconds(0))
        .build();
    Ok((jar.add(clear_sid).add(clear_csrf), Json(json!({"ok": true}))).into_response())
}

pub async fn refresh(State(state): State<AppState>, user: AuthUser, jar: CookieJar) -> AppResult<Response> {
    sqlx::query("update sessions set revoked_at = now() where id = $1")
        .bind(user.session_id)
        .execute(&state.pool)
        .await?;
    let (sid, csrf) = create_session(&state, user.user_id, user.family_id).await?;
    let (sid_cookie, csrf_cookie) = session_cookies(&state.cfg, &sid, &csrf);
    Ok((jar.add(sid_cookie).add(csrf_cookie), Json(json!({"ok": true}))).into_response())
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<serde_json::Value>> {
    let family: (uuid::Uuid, String, String, String) =
        sqlx::query_as("select id, name, currency, timezone from families where id = $1")
            .bind(user.family_id)
            .fetch_one(&state.pool)
            .await?;
    Ok(Json(json!({
        "user": {"email": user.email},
        "family": {"id": family.0, "name": family.1, "currency": family.2, "timezone": family.3}
    })))
}

#[derive(Deserialize)]
pub struct PasswordInput {
    pub current_password: String,
    pub new_password: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<PasswordInput>,
) -> AppResult<Json<serde_json::Value>> {
    if input.new_password.len() < 10 {
        return Err(AppError::BadRequest("password must be at least 10 characters".into()));
    }
    let hash: String = sqlx::query_scalar("select password_hash from users where id = $1")
        .bind(user.user_id)
        .fetch_one(&state.pool)
        .await?;
    if !verify_password(&input.current_password, &hash) {
        return Err(AppError::Unauthorized);
    }
    let new_hash = hash_password(&input.new_password)?;
    sqlx::query("update users set password_hash = $1, updated_at = now() where id = $2")
        .bind(new_hash)
        .bind(user.user_id)
        .execute(&state.pool)
        .await?;
    sqlx::query("update sessions set revoked_at = now() where user_id = $1 and id <> $2")
        .bind(user.user_id)
        .bind(user.session_id)
        .execute(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "password.change", "user", Some(user.user_id), json!({})).await;
    Ok(Json(json!({"ok": true})))
}

#[cfg(test)]
mod tests {
    use super::{hash_password, sha256_hex, verify_password};

    #[test]
    fn password_roundtrip() {
        let hash = hash_password("rahasia-keluarga-123").expect("hash");
        assert!(verify_password("rahasia-keluarga-123", &hash));
        assert!(!verify_password("salah", &hash));
        assert!(!verify_password("rahasia-keluarga-123", "bukan-hash"));
    }

    #[test]
    fn sha256_is_stable() {
        assert_eq!(sha256_hex("abc").len(), 64);
        assert_eq!(sha256_hex("abc"), sha256_hex("abc"));
        assert_ne!(sha256_hex("abc"), sha256_hex("abd"));
    }
}
