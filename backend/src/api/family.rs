use axum::extract::{Multipart, Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use image::imageops::FilterType;
use image::{DynamicImage, Rgba, RgbaImage};
use uuid::Uuid;

use crate::auth::{AppState, AuthUser};
use crate::error::{AppError, AppResult};

#[derive(serde::Serialize, sqlx::FromRow)]
pub struct Family {
    pub id: Uuid,
    pub name: String,
    pub currency: String,
    pub timezone: String,
    pub settings: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn get(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Family>> {
    let row = sqlx::query_as::<_, Family>(
        "select id, name, currency, timezone, settings, created_at from families where id = $1",
    )
    .bind(user.family_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(row))
}

#[derive(Deserialize)]
pub struct FamilyInput {
    pub name: Option<String>,
    pub currency: Option<String>,
    pub timezone: Option<String>,
    pub settings: Option<Value>,
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<FamilyInput>,
) -> AppResult<Json<Family>> {
    let name = match input.name.as_deref().map(str::trim) {
        Some("") => return Err(AppError::BadRequest("name required".into())),
        other => other,
    };
    if let Some(c) = input.currency.as_deref() {
        if c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_uppercase()) {
            return Err(AppError::BadRequest("currency must be a 3-letter ISO code".into()));
        }
    }
    if let Some(tz) = input.timezone.as_deref() {
        if tz.parse::<chrono_tz::Tz>().is_err() {
            return Err(AppError::BadRequest("invalid timezone".into()));
        }
    }
    sqlx::query(
        "update families set name = coalesce($1, name), currency = coalesce($2, currency),
            timezone = coalesce($3, timezone), settings = coalesce($4, settings), updated_at = now()
         where id = $5",
    )
    .bind(name)
    .bind(input.currency)
    .bind(input.timezone)
    .bind(input.settings)
    .bind(user.family_id)
    .execute(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "family.update", "family", Some(user.family_id), json!({})).await;
    get(State(state), user).await
}

pub async fn settings(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let data: Value = sqlx::query_scalar("select data from settings where family_id = $1")
        .bind(user.family_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(data))
}

pub async fn update_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Json(data): Json<Value>,
) -> AppResult<Json<Value>> {
    if let Some(c) = data.get("currency").and_then(|v| v.as_str()) {
        if c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_uppercase()) {
            return Err(AppError::BadRequest("currency must be a 3-letter ISO code".into()));
        }
    }
    if let Some(tz) = data.get("timezone").and_then(|v| v.as_str()) {
        if tz.parse::<chrono_tz::Tz>().is_err() {
            return Err(AppError::BadRequest("invalid timezone".into()));
        }
    }
    sqlx::query(
        "insert into settings (family_id, data, updated_at) values ($1,$2,now())
         on conflict (family_id) do update set data = $2, updated_at = now()",
    )
    .bind(user.family_id)
    .bind(&data)
    .execute(&state.pool)
    .await?;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "settings.update", "settings", None, json!({})).await;
    Ok(Json(data))
}

pub async fn activity(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<HashMap<String, String>>,
) -> AppResult<Json<Vec<Value>>> {
    let limit = q.get("limit").and_then(|v| v.parse::<i64>().ok()).unwrap_or(100).clamp(1, 500);
    let rows: Vec<(Uuid, String, String, Option<Uuid>, DateTime<Utc>, Option<String>)> = sqlx::query_as(
        "select a.id, a.action, a.entity_type, a.entity_id, a.created_at, u.email
         from activity_logs a left join users u on u.id = a.user_id
         where a.family_id = $1 order by a.created_at desc limit $2",
    )
    .bind(user.family_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                json!({"id": r.0, "action": r.1, "entity_type": r.2, "entity_id": r.3, "created_at": r.4, "user": r.5})
            })
            .collect(),
    ))
}

// ---------- logo aplikasi ----------
// Disimpan sebagai satu file di {DATA_DIR}/uploads/logo.{png,jpg,webp}; hanya satu yang boleh ada
// supaya GET /logo tidak ambigu. Tidak lewat DB: satu keluarga, satu logo.

const LOGO_TYPES: [(&str, &str); 3] = [("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp")];

fn logo_path(state: &AppState, ext: &str) -> String {
    format!("{}/logo.{ext}", state.cfg.uploads())
}

pub async fn upload_logo(
    State(state): State<AppState>,
    user: AuthUser,
    mut multipart: Multipart,
) -> AppResult<Json<Value>> {
    let dir = state.cfg.uploads();
    tokio::fs::create_dir_all(&dir).await.map_err(|e| AppError::Internal(e.to_string()))?;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        let data = field.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
        if data.len() > 2 * 1024 * 1024 {
            return Err(AppError::BadRequest("logo maksimal 2MB".into()));
        }
        let ext = match image::guess_format(&data) {
            Ok(image::ImageFormat::Png) => "png",
            Ok(image::ImageFormat::Jpeg) => "jpg",
            Ok(image::ImageFormat::WebP) => "webp",
            _ => return Err(AppError::BadRequest("logo harus PNG, JPG, atau WEBP".into())),
        };
        render_icons(&state, &data)
            .await
            .map_err(|e| AppError::BadRequest(format!("gambar logo tidak valid: {e}")))?;
        for (_, e) in LOGO_TYPES {
            let _ = tokio::fs::remove_file(logo_path(&state, e)).await;
        }
        tokio::fs::write(logo_path(&state, ext), &data)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        crate::activity::log(&state.pool, user.family_id, user.user_id, "family.logo", "family", Some(user.family_id), json!({})).await;
        return Ok(Json(json!({"ok": true, "ext": ext})));
    }
    Err(AppError::BadRequest("file logo tidak ditemukan".into()))
}

/// Publik: dipakai halaman login (belum ada sesi) dan PWA. Tanpa auth, isinya cuma gambar logo.
pub async fn logo(State(state): State<AppState>) -> Response {
    for (mime, ext) in LOGO_TYPES {
        if let Ok(bytes) = tokio::fs::read(logo_path(&state, ext)).await {
            return (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                bytes,
            )
                .into_response();
        }
    }
    // 404 jangan sampai di-cache browser: begitu logo diunggah, reload langsung memuatnya.
    (
        axum::http::StatusCode::NOT_FOUND,
        [(header::CACHE_CONTROL, "no-store")],
        "logo belum diatur",
    )
        .into_response()
}

pub async fn delete_logo(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    for (_, ext) in LOGO_TYPES {
        let _ = tokio::fs::remove_file(logo_path(&state, ext)).await;
    }
    let _ = tokio::fs::remove_dir_all(icons_dir(&state)).await;
    crate::activity::log(&state.pool, user.family_id, user.user_id, "family.logo.reset", "family", Some(user.family_id), json!({})).await;
    Ok(Json(json!({"ok": true})))
}


// ---------- ikon PWA & favicon turunan dari logo ----------
// Ikon 192/512/apple-touch/maskable/favicon dibuat ulang tiap logo diunggah dan
// disimpan di {uploads}/icons; kalau belum ada logo, endpoint menyajikan ikon bawaan.

const ICON_NAMES: [(&str, u32); 4] = [
    ("icon-192.png", 192),
    ("icon-512.png", 512),
    ("apple-touch-icon.png", 180),
    ("icon-maskable-512.png", 512),
];

fn icons_dir(state: &AppState) -> String {
    format!("{}/icons", state.cfg.uploads())
}

fn ico_from_png(png: &[u8]) -> Vec<u8> {
    // ICO dengan PNG terkompresi (didukung semua browser modern): 32x32, 32bpp
    let mut out = Vec::with_capacity(22 + png.len());
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    out.push(32);
    out.push(32);
    out.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
    out.extend_from_slice(&(png.len() as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(png);
    out
}

async fn render_icons(state: &AppState, data: &[u8]) -> Result<(), String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?;
    let dir = icons_dir(state);
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let png = |img: DynamicImage| -> Result<Vec<u8>, String> {
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(buf.into_inner())
    };
    for (name, size) in ICON_NAMES {
        let out = if name == "icon-maskable-512.png" {
            // latar warna brand + logo 78% di tengah supaya aman di area mask
            let logo = img.resize(400, 400, FilterType::Lanczos3).to_rgba8();
            let mut canvas = RgbaImage::from_pixel(512, 512, Rgba([15, 118, 110, 255]));
            let (w, h) = logo.dimensions();
            image::imageops::overlay(&mut canvas, &logo, ((512 - w) / 2) as i64, ((512 - h) / 2) as i64);
            DynamicImage::ImageRgba8(canvas)
        } else {
            img.resize_to_fill(size, size, FilterType::Lanczos3)
        };
        let bytes = png(out)?;
        tokio::fs::write(format!("{dir}/{name}"), bytes)
            .await
            .map_err(|e| e.to_string())?;
    }
    let fav = png(img.resize_to_fill(32, 32, FilterType::Lanczos3))?;
    tokio::fs::write(format!("{dir}/favicon.ico"), ico_from_png(&fav))
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn has_logo(state: &AppState) -> bool {
    LOGO_TYPES.iter().any(|(_, ext)| std::path::Path::new(&logo_path(state, ext)).is_file())
}

const DEFAULT_192: &[u8] = include_bytes!("../../../frontend/public/icon-192.png");
const DEFAULT_512: &[u8] = include_bytes!("../../../frontend/public/icon-512.png");
const DEFAULT_APPLE: &[u8] = include_bytes!("../../../frontend/public/apple-touch-icon.png");
const DEFAULT_MASKABLE: &[u8] = include_bytes!("../../../frontend/public/icon-maskable-512.png");

fn img_resp(bytes: Vec<u8>, mime: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        bytes,
    )
        .into_response()
}

pub async fn icon(State(state): State<AppState>, Path(name): Path<String>) -> Response {
    let mime = if name.ends_with(".ico") { "image/x-icon" } else { "image/png" };
    if !matches!(name.as_str(), "icon-192.png" | "icon-512.png" | "apple-touch-icon.png" | "icon-maskable-512.png" | "favicon.ico") {
        return (axum::http::StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")], "tidak ada").into_response();
    }
    if let Ok(bytes) = tokio::fs::read(format!("{}/{name}", icons_dir(&state))).await {
        return img_resp(bytes, mime);
    }
    // logo lama (sebelum fitur ikon dinamis): buat ikon saat pertama diminta
    if has_logo(&state) {
        for (_, ext) in LOGO_TYPES {
            if let Ok(data) = tokio::fs::read(logo_path(&state, ext)).await {
                if render_icons(&state, &data).await.is_ok() {
                    if let Ok(bytes) = tokio::fs::read(format!("{}/{name}", icons_dir(&state))).await {
                        return img_resp(bytes, mime);
                    }
                }
                break;
            }
        }
    }
    let fallback: &[u8] = match name.as_str() {
        "icon-512.png" => DEFAULT_512,
        "apple-touch-icon.png" => DEFAULT_APPLE,
        "icon-maskable-512.png" => DEFAULT_MASKABLE,
        _ => DEFAULT_192,
    };
    img_resp(fallback.to_vec(), mime)
}

pub async fn favicon(State(state): State<AppState>) -> Response {
    icon(State(state), Path("favicon.ico".into())).await
}

/// Manifest dinamis: ikon menunjuk ke ikon yang dibuat dari logo keluarga.
pub async fn manifest(State(state): State<AppState>) -> Response {
    let custom = has_logo(&state);
    let icons = if custom {
        json!([
            { "src": "/api/icons/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
            { "src": "/api/icons/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
            { "src": "/api/icons/icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
        ])
    } else {
        json!([
            { "src": "/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
            { "src": "/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
            { "src": "/icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
        ])
    };
    let body = json!({
        "name": "Menage — Keuangan Keluarga",
        "short_name": "Menage",
        "description": "Pencatatan keuangan keluarga dengan ledger double-entry.",
        "start_url": "/",
        "scope": "/",
        "display": "standalone",
        "display_override": ["standalone", "minimal-ui"],
        "orientation": "portrait",
        "background_color": "#0a1120",
        "theme_color": "#0f766e",
        "lang": "id",
        "categories": ["finance", "productivity"],
        "icons": icons,
        "shortcuts": [
            { "name": "Catat transaksi", "short_name": "Catat", "url": "/add/", "icons": [{ "src": if custom { "/api/icons/icon-192.png" } else { "/icon-192.png" }, "sizes": "192x192" }] },
            { "name": "Laporan", "short_name": "Laporan", "url": "/reports/" }
        ]
    });
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body.to_string(),
    )
        .into_response()
}
