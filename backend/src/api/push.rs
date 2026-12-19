use axum::extract::State;
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;
use web_push::{
    ContentEncoding, IsahcWebPushClient, SubscriptionInfo, VapidSignatureBuilder, WebPushClient,
    WebPushError, WebPushMessageBuilder,
};

use crate::auth::{AppState, AuthUser};
use crate::config::Config;
use crate::error::{AppError, AppResult};

fn vapid_path(cfg: &Config) -> String {
    format!("{}/vapid_private.pem", cfg.data_dir)
}

/// Kunci publik VAPID (base64url, titik tak terkompresi) untuk `pushManager.subscribe`.
pub async fn public_key(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Value>> {
    let pem = tokio::fs::read(vapid_path(&state.cfg))
        .await
        .map_err(|_| AppError::Internal("vapid key missing".into()))?;
    let partial = VapidSignatureBuilder::from_pem_no_sub(&pem[..])
        .map_err(|e| AppError::Internal(format!("vapid key invalid: {e}")))?;
    Ok(Json(json!({ "public_key": URL_SAFE_NO_PAD.encode(partial.get_public_key()) })))
}

#[derive(Deserialize)]
pub struct SubscribeInput {
    pub endpoint: String,
    pub keys: SubKeys,
    pub user_agent: Option<String>,
}

#[derive(Deserialize)]
pub struct SubKeys {
    pub p256dh: String,
    pub auth: String,
}

/// Tolak endpoint yang bukan HTTPS atau mengarah ke alamat lokal/privat (cegah SSRF dari server).
async fn endpoint_is_public(endpoint: &str) -> bool {
    let Some(rest) = endpoint.strip_prefix("https://") else { return false };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.len() > 255 {
        return false;
    }
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => authority,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") || host.ends_with(".local") {
        return false;
    }
    let addrs = match tokio::net::lookup_host((host, 443)).await {
        Ok(a) => a.collect::<Vec<_>>(),
        Err(_) => return false,
    };
    !addrs.is_empty()
        && addrs.iter().all(|a| match a.ip() {
            std::net::IpAddr::V4(v4) => {
                !(v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
                    || v4.is_broadcast() || v4.is_multicast() || v4.octets()[0] == 0
                    || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64))
            }
            std::net::IpAddr::V6(v6) => {
                let seg = v6.segments();
                !(v6.is_loopback() || v6.is_unspecified() || v6.is_multicast()
                    || (seg[0] & 0xfe00) == 0xfc00
                    || (seg[0] & 0xffc0) == 0xfe80
                    || v6.to_ipv4_mapped().map(|m| m.is_loopback() || m.is_private() || m.is_link_local() || m.is_unspecified()).unwrap_or(false))
            }
        })
}

pub async fn subscribe(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<SubscribeInput>,
) -> AppResult<Json<Value>> {
    if input.endpoint.len() < 12
        || input.endpoint.len() > 2048
        || input.keys.p256dh.is_empty()
        || input.keys.p256dh.len() > 512
        || input.keys.auth.is_empty()
        || input.keys.auth.len() > 256
        || !endpoint_is_public(input.endpoint.trim()).await
    {
        return Err(AppError::BadRequest("invalid push subscription".into()));
    }
    sqlx::query(
        "insert into push_subscriptions (family_id, endpoint, p256dh, auth, user_agent)
         values ($1,$2,$3,$4,$5)
         on conflict (endpoint) do update set family_id = excluded.family_id, p256dh = excluded.p256dh,
            auth = excluded.auth, user_agent = excluded.user_agent, updated_at = now()",
    )
    .bind(user.family_id)
    .bind(input.endpoint.trim())
    .bind(input.keys.p256dh.trim())
    .bind(input.keys.auth.trim())
    .bind(input.user_agent.as_deref())
    .execute(&state.pool)
    .await?;
    let count: i64 = sqlx::query_scalar("select count(*) from push_subscriptions where family_id = $1")
        .bind(user.family_id)
        .fetch_one(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "push.subscribe", "push_subscription", None, json!({})).await;
    Ok(Json(json!({ "ok": true, "subscriptions": count })))
}

#[derive(Deserialize)]
pub struct UnsubscribeInput {
    pub endpoint: String,
}

pub async fn unsubscribe(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<UnsubscribeInput>,
) -> AppResult<Json<Value>> {
    sqlx::query("delete from push_subscriptions where family_id = $1 and endpoint = $2")
        .bind(user.family_id)
        .bind(input.endpoint.trim())
        .execute(&state.pool)
        .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "push.unsubscribe", "push_subscription", None, json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

pub async fn status(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let count: i64 = sqlx::query_scalar("select count(*) from push_subscriptions where family_id = $1")
        .bind(user.family_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(json!({ "subscriptions": count })))
}

fn rupiah(amount: Decimal) -> String {
    let raw = format!("{:.0}", amount);
    let (sign, digits) = match raw.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", raw.as_str()),
    };
    let mut out = String::new();
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    let grouped: String = out.chars().rev().collect();
    format!("Rp {sign}{grouped}")
}

async fn send_to(
    client: &IsahcWebPushClient,
    pem: &[u8],
    endpoint: &str,
    p256dh: &str,
    auth: &str,
    payload: &Value,
) -> Result<(), WebPushError> {
    let info = SubscriptionInfo::new(endpoint, p256dh, auth);
    let mut sig = VapidSignatureBuilder::from_pem(pem, &info)?;
    sig.add_claim("sub", "mailto:admin@revaldi.cv");
    let sig = sig.build()?;
    let body = payload.to_string();
    let mut builder = WebPushMessageBuilder::new(&info);
    builder.set_payload(ContentEncoding::Aes128Gcm, body.as_bytes());
    builder.set_vapid_signature(sig);
    builder.set_ttl(86400 * 3);
    client.send(builder.build()?).await
}

fn due_text(due: NaiveDate, today: NaiveDate) -> String {
    let days = (due - today).num_days();
    match days {
        d if d > 1 => format!("jatuh tempo {d} hari lagi"),
        1 => "jatuh tempo besok".into(),
        0 => "jatuh tempo hari ini".into(),
        d => format!("sudah lewat {} hari", -d),
    }
}

/// Kirim pengingat untuk tagihan belum bayar yang jatuh tempo <= 5 hari lagi.
/// Dipanggil scheduler tiap 5 menit; `reminded_at` mencegah pengingat ganda.
pub async fn notify_due(state: &AppState) -> i64 {
    let tz_rows: Vec<(Uuid, String)> = sqlx::query_as("select id, timezone from families")
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default();
    let today_by_family: std::collections::HashMap<Uuid, NaiveDate> = tz_rows
        .into_iter()
        .map(|(id, tz)| {
            let tz: chrono_tz::Tz = tz.parse().unwrap_or(chrono_tz::UTC);
            (id, Utc::now().with_timezone(&tz).date_naive())
        })
        .collect();
    let bills: Vec<(Uuid, Uuid, String, Decimal, NaiveDate)> = match sqlx::query_as(
        "select id, family_id, name, amount, due_date from bills
         where status = 'unpaid' and reminded_at is null
         order by due_date",
    )
    .fetch_all(&state.pool)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!("push: query bills failed: {e}");
            return 0;
        }
    };
    if bills.is_empty() {
        return 0;
    }
    let pem = match tokio::fs::read(vapid_path(&state.cfg)).await {
        Ok(p) => p,
        Err(_) => return 0,
    };
    let client = match IsahcWebPushClient::new() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("push: client init failed: {e:?}");
            return 0;
        }
    };
    let mut notified = 0;
    for (bill_id, family_id, name, amount, due) in bills {
        let today = today_by_family.get(&family_id).copied().unwrap_or_else(|| Utc::now().date_naive());
        if due > today + chrono::Duration::days(5) {
            continue;
        }
        let subs: Vec<(String, String, String)> = match sqlx::query_as(
            "select endpoint, p256dh, auth from push_subscriptions where family_id = $1",
        )
        .bind(family_id)
        .fetch_all(&state.pool)
        .await
        {
            Ok(rows) => rows,
            Err(_) => Vec::new(),
        };
        if subs.is_empty() {
            continue;
        }
        let payload = json!({
            "title": format!("Tagihan: {name}"),
            "body": format!("{} · {}", rupiah(amount), due_text(due, today)),
            "url": "/bills/",
            "tag": format!("bill-{bill_id}"),
            "due_date": due.to_string(),
        });
        let mut delivered = 0;
        for (endpoint, p256dh, auth) in &subs {
            match send_to(&client, &pem, endpoint, p256dh, auth, &payload).await {
                Ok(()) => delivered += 1,
                Err(WebPushError::EndpointNotValid(_)) | Err(WebPushError::EndpointNotFound(_)) => {
                    let _ = sqlx::query("delete from push_subscriptions where endpoint = $1")
                        .bind(endpoint)
                        .execute(&state.pool)
                        .await;
                }
                Err(e) => tracing::warn!("push: send failed: {e:?}"),
            }
        }
        if delivered > 0 {
            notified += 1;
            tracing::info!("push: reminder sent for bill {name} ({delivered} device)");
            // Tandai terkirim hanya bila minimal satu perangkat menerima; kegagalan sementara dicoba lagi.
            let _ = sqlx::query("update bills set reminded_at = now() where id = $1")
                .bind(bill_id)
                .execute(&state.pool)
                .await;
        } else {
            tracing::warn!("push: reminder for bill {name} not delivered, will retry");
        }
    }
    notified
}

/// Kirim notifikasi percobaan ke perangkat keluarga ini (dari tombol Pengaturan).
pub async fn test_push(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let pem = tokio::fs::read(vapid_path(&state.cfg))
        .await
        .map_err(|_| AppError::Internal("vapid key missing".into()))?;
    let subs: Vec<(String, String, String)> = sqlx::query_as(
        "select endpoint, p256dh, auth from push_subscriptions where family_id = $1",
    )
    .bind(user.family_id)
    .fetch_all(&state.pool)
    .await?;
    if subs.is_empty() {
        return Err(AppError::BadRequest("belum ada perangkat yang berlangganan".into()));
    }
    let client = IsahcWebPushClient::new().map_err(|e| AppError::Internal(format!("push client: {e:?}")))?;
    let payload = json!({
        "title": "Pengingat tagihan aktif",
        "body": "Notifikasi berfungsi. Pengingat dikirim 5 hari sebelum jatuh tempo.",
        "url": "/bills/",
        "tag": "menage-test",
    });
    let mut delivered = 0;
    for (endpoint, p256dh, auth) in &subs {
        match send_to(&client, &pem, endpoint, p256dh, auth, &payload).await {
            Ok(()) => delivered += 1,
            Err(e) => tracing::warn!("push: test send failed: {e:?}"),
        }
    }
    crate::activity::log(&state.pool, user.family_id, user.user_id, "push.test", "push_subscription", None, json!({"sent": delivered, "total": subs.len()})).await;
    Ok(Json(json!({ "ok": true, "sent": delivered, "total": subs.len() })))
}
