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
10. Fix bug frontend: `wallets/{id}/archive` POST → `DELETE /wallets/{id}` body `{active:false}`; `members/{id}/archive` POST body `{active:false}`.
11. Fix bug fatal `lib/api.ts`: `api()` tanpa `method` selalu GET walau ada `json` → login form kirim GET+body → 405 → halaman login selalu "Email atau password salah". Sekarang `json` tanpa method = POST.
12. Fix `public/sw.js`: cache-first untuk SEMUA request same-origin membuat HTML login lama terus disajikan setelah deploy (login form tetap gagal walau build baru). Sekarang: aset ber-hash (`/_next/static/`, ekstensi statis) cache-first, dokumen network-first, CACHE=`menage-v2`.
13. Goals page: `release()` tadinya tidak terpakai (tidak ada daftar alokasi). Tambah tombol "Lihat alokasi" → `GET /goals/{id}/progress`, render tiap alokasi + tombol "Rilis" (`POST /goals/{gid}/allocations/{aid}/release`).
14. Verifikasi live via curl (login admin → cookie+CSRF): wallet list/detail, allocation 500000 → `allocated` naik, `free_balance` turun, `balance` tetap; release → `allocated` 0; bill pay → transaksi `EXP` dibuat; `POST /recurring/run` → `{"created":0}` (next_run 2027-01-05, belum jatuh tempo, idempotent benar); `POST /backups/{id}/validate` → `checksum_ok:true`; `DELETE /wallets/{id}` body `{active:false}` via domain → 200; summary `ledger_imbalance=0`.
15. Verifikasi browser (Chromium headless lewat Cloudflare): form login → redirect `/`, dashboard render angka, `/wallets/` & `/goals/` render data dari API, service worker aktif. Semua halaman 200: `/ /goals/ /wallets/ /members/ /settings/ /manifest.webmanifest`.
16. `git init -b main` + commit pertama `603a896` (760K, `.env`/`target`/`node_modules`/`out`/`data` di-ignore, `git ls-files` bersih dari secret).
17. Data demo di DB produksi: wallet "Kas Rumah" + "Dompet Uji Domain" (archived), 2 transaksi (Gaji 2.000.000 / Belanja 15.000), 1 goal "Dana Pendidikan", 1 bill "Listrik Desember" (paid), 1 recurring "Iuran sampah", 1 member "Uji Anggota". Hapus manual kalau mau mulai bersih.

## TODO / yang belum

- [ ] Hasil audit kepatuhan DOC: **AUDIT-DOC-COMPLIANCE.md** (2026-12-17). Temuan P0: tidak ada automated test; PWA belum installable (ikon 192/512 raster + maskable, tombol Install, prompt update, offline draft); security header nginx belum ada; bug filter tanggal halaman Laporan (`from`/`to` vs `start`/`end`). Kerjakan sesuai urutan di bagian 5 file tersebut.

- [x] Rebuild frontend setelah fix archive body + api() method + sw.js.
- [x] `git init` + commit pertama.
- [ ] Uji `POST /backups/{id}/restore` end-to-end di DB terpisah (belum diuji; validate sudah OK).
- [ ] Commit berikutnya tiap ada perubahan (jangan biarkan working tree kotor).
- [ ] Uji `POST /backups/{id}/restore` end-to-end (GUC menage.restore) sekali di db test `menage_money_test` kalau mau aman.
- [ ] Cloudflare: cek rule redirect `/id` di zona revaldi.cv (dulu https://app.revaldi.cv/ sempat 302 → /id; sekarang 200 — kemungkinan rule sudah dinonaktifkan atau hanya path `/`).
- [ ] Setelah deploy ulang, `curl -sI https://app.revaldi.cv/manifest.webmanifest` → 200; test install PWA di Chrome (android).

## Pitfall terverifikasi

- `write_file` ke /etc/systemd/system ditolak; salin dari `deploy/` via `cp` + `systemctl daemon-reload` (perlu approval user).
- Binary debug lama memegang port 8081 → service panic `AddrInUse`; `pkill -f target/debug/menage` sebelum restart service.
- DELETE handler dengan `Json<T>` body butuh content-type + body; frontend harus kirim `json:`.
- `.env` milik root chmod 600; jangan commit. `ADMIN_PASSWORD`/`DATABASE_URL` password acak di `/root/.hermes/cache/scratch/dbpass` dan `backend/.env` — nilai TIDAK boleh disalin ke dokumen/kode/commit.
- Next build dengan RAM terbatas: `NODE_OPTIONS=--max-old-space-size=1536 pnpm build`.
- `api()` di `lib/api.ts` sekarang default POST bila ada `json`, GET bila tidak. Handler mutasi tetap wajib sebut `method` eksplisit untuk PUT/DELETE.
- Service worker: kalau deploy terlihat "tidak berubah" padahal `out/` baru, cek `CACHE` di `public/sw.js` (naikkan versi) dan pastikan dokumen tidak cache-first.
- Service worker hanya di origin nyata; uji dengan browser (curl tidak menunjukkan masalah SW).
- Route recurring: `POST /recurring/run` (bukan `/recurring/{id}/run`); alokasi goal dibaca dari `GET /goals/{id}/progress` (bukan `/goals/{id}`).
- Next 15 menulis `tsconfig.json` otomatis (`allowJs`, `resolveJsonModule`, `isolatedModules`) — biarkan, jangan revert.

## 2026-12-17 (lanjutan) — audit + perbaikan menyeluruh + UI mobile + grafik + tema

Backend:
- `src/api/reports.rs` ditulis ulang: filter `wallet_id`/`member_id`/`category_id` di summary & cash-flow & grouped & members; `interval=day|week|month|year`; handler baru `reconciliation` dan `savings`; `charts` kini menyertakan `savings`.
- `src/main.rs`: route `/reports/reconciliation`, `/reports/savings`; `DefaultBodyLimit` 12MB pada route unggah bukti.
- `src/auth.rs`: `rate_limited(state,key,max)` publik; logout menulis activity log; `unwrap()` mutex diganti `unwrap_or_else(into_inner)`; unit test hash/sha256.
- `src/error.rs`: varian `RateLimited` (429). `src/api/exports.rs` & `backups.rs`: rate limit 6/menit & 3/menit; `unwrap()` serialisasi backup dihapus.
- `src/api/transactions.rs`: **bug lama ditemukan & diperbaiki** — `SELECT` sudah memuat `from transactions t`, lalu `filter` juga mulai dengan `from transactions t`, sehingga `GET /transactions` selalu 500 (`syntax error at or near "from"`). Filter sekarang mulai dari `where ...`, count memakai `select count(*) from transactions t {filter}`.
- `src/exporters.rs`: unit test `csv_safe`.

Frontend:
- `app/globals.css` ditulis ulang: design token light/dark, `[data-theme="dark"]`, kartu, tag, list, toast, app bar, bottom tab bar, FAB, safe-area, target sentuh 16px.
- `components/Shell.tsx`: sidebar + app bar sticky + 5 slot tab + FAB `/add/`, `ThemeToggle`, `Pwa`.
- `components/Charts.tsx` (SVG murni): `FlowChart`, `Donut`, `Ring`. `components/Icons.tsx`: set ikon inline. `components/Pwa.tsx`: prompt install + notifikasi versi baru.
- `app/page.tsx`: dashboard hero + grafik + daftar transaksi/target/tagihan.
- `app/reports/page.tsx`: filter `start`/`end`, granularitas, donut, ring tabungan, tabel rekonsiliasi, laporan anggota.
- `app/add/page.tsx`: catat cepat (nominal besar, tombol cepat, simpan draf/posting).
- `app/transactions/page.tsx`: tombol Posting (draf) + unggah bukti per transaksi.
- `app/layout.tsx`: tema sebelum paint, metadata ikon PNG/apple, registrasi SW + event `sw-update`.
- PWA: `public/sw.js` v3 (tanpa auto `skipWaiting`, fallback `offline.html`), `public/offline.html`, ikon PNG 192/512/maskable/apple (dibuat via Pillow), manifest diperbarui (shortcut, display_override, lang).

Infra:
- `deploy/menage-headers.conf` + `/etc/nginx/snippets/menage-headers.conf` (+ varian `-tls` dengan HSTS). Dipasang di blok 443, `location = /sw.js`, dan `location /_next/static/` (location yang punya `add_header` sendiri kehilangan header level server).

Verifikasi: `cargo test` 4/4 lulus; `cargo build --release` bersih (warning unused import lama); `pnpm build` sukses (15 rute); `systemctl is-active menage-money` active; `GET /api/health` ok; header keamanan tampil di `curl -sI`; seluruh halaman 200 tanpa teks `.err`; dark mode terverifikasi `bg rgb(10,17,32)`; unggah bukti 3MB → 200; posting draf → 200; `POST /transactions` lewat halaman `/add/` tersimpan; `ledger_imbalance` 0.

Catatan alat: `read_file` mengembalikan prefix `N|`. Saat menyalin hasilnya lewat `execute_code`, prefix itu harus dibuang (`re.sub(r'(?m)^\d+\|','',s)`) sebelum ditulis balik, kalau tidak file jadi rusak.
