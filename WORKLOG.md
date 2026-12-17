# WORKLOG — Menage Money (app.revaldi.cv)

Catatan kerja berkelanjutan. Sumber kebenaran: `DOC WEB.md.txt` (WAJIB dibaca ulang tiap sesi).
Bahasa kerja: Indonesia. Stack: Rust axum + Postgres (backend) · Next.js static export (frontend/PWA).

## Status: PRODUCTION LIVE

- https://app.revaldi.cv — frontend statis + API proxy `/api` → 127.0.0.1:8081.
- Backend: `systemd` unit `menage-money.service` (release binary), auto-restart, enable on boot.
- TLS: Let's Encrypt via certbot (auto-renew), Cloudflare proxy DNS-only? → CF Full mode menunjuk origin 443; origin punya cert sendiri.
- DB: Postgres 16.16, role `menage`, db `menage_money`.

## Cara deploy (setelah perubahan)

```bash
# backend
cd /var/www/menage-money/backend
export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=2
cargo build --release
systemctl restart menage-money && journalctl -u menage-money -n 20 --no-pager

# frontend
cd /var/www/menage-money/frontend
pnpm build          # hasil di frontend/out
# out/ langsung diserve oleh nginx (root=/var/www/menage-money/frontend/out); tidak perlu copy
```

## Struktur

- `backend/` — binary `menage`: src/{main,config,error,auth,db,ledger,activity,exporters}.rs, src/api/{mod,backups,bills,categories,exports,family,goals,members,recurring,reports,transactions,wallets}.rs, migrations/0001_init.sql, .env (chmod 600, root).
- `frontend/` — Next 15.5.4 `output:"export"`: app/ (11 halaman), components/Shell.tsx, lib/api.ts, public/{sw.js,manifest.webmanifest,icon.svg}.
- `deploy/` — `app.revaldi.cv.conf` (nginx), `menage-money.service` (systemd). Salinan yang aktif ada di /etc.
- `data/` — dir tulis runtime (exports/backups/attachments), milik www-data.

## Endpoint API (prefix /api di nginx di-strip)

`/health` · `/auth/{login,logout,refresh,me,password}` · `/family` + `/family/settings` · `/activity` ·
`/members` (+`/{id}`, `/{id}/archive` body `{active:bool}`) · `/wallets` (+`/{id}` PUT/DELETE body `{active:bool}`,
`/{id}/transactions`) · `/categories` · `/transactions` (+`/{id}/post|reverse|attachments`) ·
`/goals` (+`/{id}/allocate|progress`, `/{goal_id}/allocations/{alloc_id}/release`) · `/bills` (+`/{id}/pay`) ·
`/recurring` (+`/run`) · `/reports/{overview,summary,cash-flow,expenses,income,wallets,members,charts,recent-transactions}` ·
`/exports` (+`/{id}/download`) · `/backups` (+`/{id}/download|validate|restore`).

## Aturan auth (dari DOC, diwajibkan)

- Login: `POST /auth/login {"email":"admin@menage.local","password":<ADMIN_PASSWORD>}` → set cookie HttpOnly.
- CSRF: baca cookie `csrf`, kirim header `x-csrf-token` di tiap mutasi.
- Password Argon2id; token sesi disimpan hash SHA-256; `SECURE_COOKIES=1`.
- Ledger: jumlah debit=credit; transfer/allokasi bukan income/expense; reversal sekali (partial unique index).
- Backup TIDAK memuat password hash/token/secret; restore butuh `{confirm,checksum}` + GUC `menage.restore`.
- CSV export: prefix `'` anti formula injection + BOM UTF-8.

## Sesi 2026-12-17 (ringkas, kronologis)

1. Baca DOC; probe env (node 26, pnpm, psql 16, nginx, RAM 3.6G, TIDAK ada Docker → pilih Postgres native; Rust diinstal sesi ini).
2. Buat role+db `menage`/`menage_money`; tulis Cargo.toml + migration 0001 (20+ tabel, pgcrypto, `amount numeric(20,2) check(amount<>0)`, `tx_reversal_once` unique partial).
3. Tulis semua src (config/error/auth/db/ledger/activity + 12 modul API + exporters + main router + recurring task).
4. Trigger `ledger_entries_immutable()` — hanya boleh tulis saat GUC `menage.restore='on'`.
5. Build loop: E0119 (derive gabung di exports.rs), E0382 (user.clone di reports.rs), AuthUser Clone, Arc cfg di main.rs, route goals release → HIJAU.
6. Smoke test local: health, login, family, wallet, transaksi expense+income, reports, exports xlsx, backups → OK.
7. Frontend: scaffold + 11 halaman (dashboard, transactions, wallets, members, goals, bills, recurring, reports, settings, login, more) + PWA (sw.js, manifest, icon). `pnpm build` HIJAU (11 rute statis).
8. Domain: vhost nginx + proxy /api → 8081; certbot cert; CF https → origin 443 OK. Verifikasi login+overview+create wallet via domain → 200.
9. systemd unit menage-money.service; fix bind conflict (kill binary debug); aktif + enable.
10. Fix bug frontend: `wallets/{id}/archive` POST → `DELETE /wallets/{id}` body `{active:false}`; `members/{id}/archive` POST body `{active:false}`. **REBUILD frontend wajib setelah ini.**
11. git init + commit pertama (belum dilakukan — lihat TODO).

## TODO / yang belum

- [ ] Rebuild frontend (`pnpm build`) setelah fix archive body; verifikasi halaman wallets/members arsip.
- [ ] `git init` + `.gitignore` + commit pertama (backend target/, frontend node_modules+out/, data/, .env TIDAK ikut).
- [ ] Update WORKLOG ini tiap perubahan.
- [ ] Uji `POST /backups/{id}/restore` end-to-end (GUC menage.restore) sekali di db test `menage_money_test` kalau mau aman.
- [ ] Cloudflare: cek rule redirect `/id` di zona revaldi.cv (dulu https://app.revaldi.cv/ sempat 302 → /id; sekarang 200 — kemungkinan rule sudah dinonaktifkan atau hanya path `/`).
- [ ] Setelah deploy ulang, `curl -sI https://app.revaldi.cv/manifest.webmanifest` → 200; test install PWA di Chrome (android).

## Pitfall terverifikasi

- `write_file` ke /etc/systemd/system ditolak; salin dari `deploy/` via `cp` + `systemctl daemon-reload` (perlu approval user).
- Binary debug lama memegang port 8081 → service panic `AddrInUse`; `pkill -f target/debug/menage` sebelum restart service.
- DELETE handler dengan `Json<T>` body butuh content-type + body; frontend harus kirim `json:`.
- `.env` milik root chmod 600; jangan commit. `ADMIN_PASSWORD`/`DATABASE_URL` password acak di `/root/.hermes/cache/scratch/dbpass` dan `backend/.env` — nilai TIDAK boleh disalin ke dokumen/kode/commit.
- Next build dengan RAM terbatas: `NODE_OPTIONS=--max-old-space-size=1536 pnpm build`.
