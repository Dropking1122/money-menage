# Full Fresh Audit — Menage Money

- Tanggal audit: 2026-12-18
- Metode: static review menyeluruh (read-only), verifikasi struktur, route, migrasi, frontend, deploy, dan menjalankan `cargo test --offline` (4 test lulus).
- Perubahan kode saat audit: **tidak ada**. File ini hanya dokumen hasil audit.
- Cakupan: `backend/src`, `backend/migrations`, `frontend/app`, `frontend/components`, `frontend/lib`, `frontend/public`, `deploy`, konfigurasi Nginx aktif, serta konfigurasi build (`Cargo.toml`, `package.json`, `next.config.mjs`).
- Catatan: `AUDIT-DOC-COMPLIANCE.md` (audit kepatuhan dokumen yang sudah ada) dan `DOC WEB.md.txt` tidak diubah; audit ini adalah audit kode segar dan independen.

---

## 1. Ringkasan Eksekutif

Aplikasi keuangan keluarga single-family dengan backend Rust/Axum + PostgreSQL dan frontend Next.js 15 static export PWA (nginx).

Skala kode sumber:
- Backend: 21 file Rust, ±5.270 baris; 3 file migrasi SQL, 294 baris.
- Frontend: 15 file halaman (`app`), 6 komponen, 2 lib, 8 file publik PWA; total ±5.900 baris termasuk 815 baris CSS.
- Deploy: 3 file (`app.revaldi.cv.conf`, `menage-headers.conf`, `menage-money.service`).
- Test: 4 unit test backend (`auth::tests` 2, `exporters::tests` 2), semuanya lulus; tidak ada test API/integrasi/frontend/CI.
- Temuan: **0 Critical, 9 High, 11 Medium, 14 Low** (detail di Bagian 8; L-13 dan L-15 digabung ke M-06/M-07).

Kesimpulan:
- Fondasi keamanan inti cukup baik: Argon2, session token di-hash, cookie `HttpOnly`/`Secure`/`SameSite`, CSRF double-submit, semua query terparameterisasi, double-entry ledger dengan trigger immutability, reverse unik via partial index, backup checksum + transaksi restore.
- Masalah terbesar ada di **integritas data/konkurensi**, **cross-family reference validation**, **restore yang destruktif dan tidak lengkap**, serta **beberapa fitur UI yang mati/rusak** (lampiran bukti transaksi, range "Semua", penyesuaian negatif).
- Tidak ditemukan indikasi SQL injection, XSS berbasis `dangerouslySetInnerHTML`, SSRF, atau RCE langsung.

---

## 2. Arsitektur & Alur Data

1. Browser memuat static export Next.js dari `/var/www/menage-money/frontend/out` lewat nginx (`app.revaldi.cv`).
2. Request `/api/*` diproxy nginx ke Axum `127.0.0.1:8081` dengan prefix `/api` di-strip.
3. Axum memakai PostgreSQL (`menage_money`) via sqlx pool (maks 10 koneksi, timeout 5 detik).
4. Auth: cookie `sid` (token acak, disimpan hash SHA-256 di tabel `sessions`) + cookie CSRF; mutasi non-GET wajib header `X-CSRF-Token` yang hash-nya dicocokkan dengan `sessions.csrf_hash`.
5. Uang dicatat di ledger double-entry (`ledger_entries` debit/credit); `transactions.status` draft→posted→reversed; trigger DB menolak UPDATE/DELETE `ledger_entries` kecuali setting sesi `menage.restore = 'on'`.
6. Scheduler background (setiap beberapa detik/interval di `main.rs`, baris 48–58) menjalankan pembersihan export dan `recurring::run_due`. Push reminder dikirim untuk tagihan jatuh tempo.
7. Export dan backup dibuat sebagai job async, file disimpan di `data/exports` dan `data/backups`, diunduh lewat endpoint terautentikasi.

Struktur direktori sumber (dengan jumlah baris):

```
backend/src/
  main.rs 186
  auth.rs 296
  config.rs 31
  db.rs 97
  error.rs 47
  activity.rs 29
  ledger.rs 182
  exporters.rs 250
  api/mod.rs 12
  api/transactions.rs 609
  api/reports.rs 499
  api/exports.rs 417
  api/backups.rs 347
  api/family.rs 347
  api/bills.rs 275
  api/push.rs 256
  api/recurring.rs 242
  api/wallets.rs 210
  api/goals.rs 208
  api/members.rs 175
  api/categories.rs 106
backend/migrations/
  0001_init.sql 277
  0002_bill_repeat.sql 3
  0003_push_reminders.sql 14
frontend/
  app/layout.tsx 54, globals.css 815
  app/page.tsx 417 (Dashboard)
  app/login/page.tsx 53
  app/add/page.tsx 178 (Tambah cepat)
  app/transactions/page.tsx 384
  app/wallets/page.tsx 216
  app/members/page.tsx 161
  app/goals/page.tsx 266
  app/bills/page.tsx 319
  app/recurring/page.tsx 235
  app/reports/page.tsx 238
  app/settings/page.tsx 483
  app/more/page.tsx 45
  app/about/page.tsx 94
  components/Shell.tsx 207, Charts.tsx 211, Modal.tsx 129, Pwa.tsx 97, Bell.tsx 84, Icons.tsx 54
  lib/api.ts 53, accent.ts 43
  public/sw.js 95, manifest.webmanifest 24, offline.html 30, icons
deploy/
  app.revaldi.cv.conf 51, menage-headers.conf 7, menage-money.service 22
```

---

## 3. Audit Backend

### 3.1 `main.rs` & `config.rs` & `db.rs`
- Startup: load `.env`, tracing, config dari env (`DATABASE_URL`, `BIND` default `127.0.0.1:8081`, `DATA_DIR` default `./data`, `SECURE_COOKIES` default true), koneksi pool, migrate via `sqlx::migrate!`, `create_dir_all` untuk uploads/exports/backups, bootstrap admin/family default, lalu spawn tugas background cleanup export + reminder.
- Route publik: `/health`, `/auth/login`; route auth: bootstrap/me/logout/refresh/change-password; route terproteksi lain di bawah `AuthUser`.
- `db::bootstrap`: membuat family, settings, user admin (password dari env atau generate 12 byte hex, dicetak sekali), plus kategori income/expense default. `on conflict do nothing` pada kategori valid karena ada `unique (family_id, kind, name)`.
- Temuan: `ReadWritePaths` systemd mengizinkan user service menulis seluruh direktori `backend/` termasuk `.env` dan binary (lihat L-08).
- Config family `timezone`/`currency` tidak dipakai backend (lihat M-03).

### 3.2 `auth.rs`
- Password Argon2; verify constant-time via crate. Session token 32 byte acak disimpan SHA-256; cookie `HttpOnly`, `SameSite=Lax`/`Strict` (sesuai kode cookie), `Secure` mengikuti config; CSRF token disimpan sebagai hash dan dicek pada semua mutasi.
- Rate limit login 10/menit per `(X-Forwarded-For, email)`. Temuan: nilai header diambil apa adanya dari request (nginx meneruskan `X-Forwarded-For` klien + IP asli), sehingga bisa dipalsukan; map `login_guard` tidak pernah dibersihkan (unbounded memory). Lihat M-01.
- `refresh` me-revoke session lama lalu membuat session baru; `change_password` mewajibkan ≥10 karakter, verifikasi password lama, me-revoke session lain. Baik.
- Login dengan email tidak dikenal langsung mengembalikan 401 tanpa verifikasi Argon2 (timing/user enumeration slight). Lihat L-11.
- Test: `sha256_is_stable`, `password_roundtrip` lulus.

### 3.3 `ledger.rs` & `exporters.rs`
- `ledger::post`: membuat/menemukan akun ledger (wallet, income/expense/transfer/equity), menyusun pasangan debit-credit seimbang, menolak tipe tak dikenal, menolak posting jika entry sudah ada atau tidak seimbang; nilai `amount > 0` divalidasi pemanggil. `balance`, `free_balance`, `reconcile` disediakan.
- Trigger DB `ledger_entries_immutable` memblokir update/delete; bypass hanya `menage.restore=on`.
- `exporters.rs`: CSV dengan guard formula injection (`'` prefix untuk `=`, `@`), quoting koma/kutip; XLSX dengan rust_xlsxwriter; PDF ditulis manual (A4, Helvetica, escape `\ ( )`, potong baris 115 karakter).
- Test: `guards_formula_injection`, `quotes_when_needed` lulus.
- Keterbatasan PDF: byte UTF-8 langsung dimasukkan ke content stream dengan font Helvetica tanpa encoding WinAnsi/Unicode map, sehingga karakter non-ASCII (emoji, aksara non-Latin) berpotensi rusak; teks panjang dipotong, tidak wrap; gambar tidak didukung. Lihat L-12.
- Warning compiler: konstanta `EQUITY_OPENING` tidak dipakai (dead code ringan).

### 3.4 API `transactions.rs`
- Endpoint: list (filter tanggal/tipe/status/wallet/kategori/member/search, limit max 500), create (draft/posted; validasi tipe, wallet family-scoped, transfer wajib wallet tujuan, idempotency key unik per family), detail, update, delete draft, post, reverse, replace, upload/list/download attachment.
- `create` memvalidasi referensi wallet/category/member milik family; mendukung idempotency key; posted langsung memanggil ledger dalam transaksi DB.
- `post_tx` (baris 329–361): baca existing di luar transaksi DB; jika `posted` return existing (idempotent); `reversed` conflict; lalu mulai transaksi, panggil `ledger::post`, update status `posted`. **Tanpa row lock / tanpa `where status='draft'` pada update** → dua request post bersamaan dapat sama-sama lolos cek dan memposting ledger ganda. Lihat H-02.
- `reverse` (baris 363–419): hanya posted non-reversal; membuat transaksi `reversal` dengan deskripsi `Pembatalan: ...`, menukar debit/credit, set asli `reversed`. Partial unique index `tx_reversal_once on transactions(reversal_of)` mencegah reversal ganda (request kedua gagal di insert). Namun `entry_date` reversal memakai `current_date` (bukan tanggal transaksi asli) dan laporan hanya menjumlahkan tipe `income`/`expense` berstatus `posted`; transaksi asli yang di-reverse hilang dari bulan aslinya dan baris reversal tidak tampil di laporan bulanan. Lihat M-09.
- `replace` (baris ±425–528): membuat transaksi baru, menandai yang lama `reversed` (juga rawan race serupa), lalu log activity, semua dalam transaksi DB.
- Attachment: MIME allowlist (`image/jpeg`, `image/png`, `image/webp`, `application/pdf`), ekstensi ditentukan dari MIME, path file digenerate (bukan nama asli), ukuran total dibatasi multipart/ukuran request. MIME hanya dipercaya dari header klien tanpa validasi magic bytes; nama asli di `Content-Disposition` hanya menghapus tanda kutip (tidak menormalkan CR/LF/non-ASCII). Lihat M-06 dan L-13.
- **UI tidak pernah memanggil upload/list/download attachment**; fungsi `uploadProof` di `transactions/page.tsx:183` tidak dirender dan tidak ada input file. Lihat H-01.

### 3.5 API `reports.rs`
- Endpoint summary, cashflow, categories, wallets, members/people, net-worth/ledger, activity, dll. Semua query memfilter `family_id = $user.family_id`; parameter filter wallet/member/category di-bind sebagai UUID; interval bucket di-whitelist (`day/week/month/year`, fallback month).
- Default tanggal: `start` = awal bulan berjalan (UTC) dan `end` = hari ini (UTC). Query memakai `t.status='posted'` dan hanya `transaction_type IN ('income','expense')` (transfer/reversal tidak dijumlahkan sebagai income/expense; assets dari ledger balance).
- Aset dan alokasi dihitung dari seluruh waktu (tidak terpengaruh filter tanggal), sesuai desain saldo berjalan.
- Temuan tanggal: semua default "hari ini" memakai UTC, bukan `families.timezone`; lihat M-03.

### 3.6 API `goals.rs`
- CRUD savings goals dan endpoint progress/allocations/allocate/release.
- `create` validasi nama & target > 0; `owner_member_id` tidak divalidasi milik family (FK global) → bisa mereferensikan member family lain dan nama ikut ter-join di SELECT. `update` tidak memvalidasi nama/target/owner/status di application layer (sebagian ditolak constraint DB), dan mengizinkan perubahan status langsung.
- `allocate`: cek `amount > 0`, cek goal aktif, mengambil `free_balance` **di luar transaksi DB**, lalu insert alokasi. Dua alokasi bersamaan dapat melewati free balance; pengeluaran biasa juga tidak mengurangi/menolak alokasi sehingga free balance bisa negatif. Lihat H-04 dan M-05.
- `release` mengubah status alokasi; ada activity log untuk create/allocate/release; update goal tidak tercatat di activity log.
- Progress membaca alokasi aktif per goal, aman family-scoped.

### 3.7 API `bills.rs`
- CRUD tagihan + pay; tagihan bulanan membuat bill berikutnya saat dibayar (`0002_bill_repeat.sql`).
- `pay`: membaca bill di luar transaksi, cek `status == paid` di luar transaksi, lalu mulai transaksi DB: insert expense transaction dengan **`input.wallet_id` tanpa validasi wallet milik family**, panggil ledger, insert bill_payments, update status paid, dan jika repeat monthly insert bill berikutnya. Dua request pay bersamaan dapat sama-sama lolos cek dan mencatat pembayaran ganda; wallet dari family lain juga bisa dipakai. Lihat H-03 dan H-08.
- `create`/`update` tidak memvalidasi `wallet_id`/`category_id` milik family; hanya FK global. Lihat H-08.
- Activity log hanya untuk create & pay; update/delete tidak tercatat.

### 3.8 API `recurring.rs`
- CRUD transaksi berulang + `run_due` scheduler + `run_now`.
- `create` memvalidasi tipe (`income|expense|transfer`), frekuensi (`daily|weekly|monthly|yearly|custom`), amount > 0, transfer wajib `transfer_wallet_id`; tetapi referensi wallet/category/member tidak divalidasi family-scoped.
- `update` **tidak menjalankan validasi apa pun** yang ada di `create`; constraint DB tetap menolak tipe/frekuensi/amount/interval invalid, **tetapi DB tidak punya constraint "transfer wajib punya transfer_wallet_id"**. Recurring transfer dengan `transfer_wallet_id = null` bisa dibuat lewat update; ketika jatuh tempo, insert transaksi melanggar constraint `transactions` lalu error meng-abort seluruh `run_due` sehingga transaksi berulang lain setelahnya terblokir dan item bermasalah tetap due (loop poison). Lihat H-07.
- `run_due`: ambil max 50 due, klaim eksekusi via unique `(recurring_id, run_date)` (idempotent per run date, bagus), insert transaksi + ledger dalam satu transaksi DB, update next_run_date. `created_by` diambil dari user pertama global (bukan user family terkait). Error satu item menghentikan loop (`?`), tidak di-skip.
- `advance` monthly/years memakai `day.min(28)` sehingga tanggal 29–31 bergeser permanen ke tanggal 28 untuk bulan-bulan berikutnya. Lihat M-10.
- `run_now` bisa dipanggil user terautentikasi mana pun dan memproses semua family (single-family saat ini). Lihat L-10.
- `custom` frequency dalam praktik dihitung seperti daily (fallback `_ => date + days`), tidak ada penjadwalan khusus. Lihat L-14.

### 3.9 API `wallets.rs`, `members.rs`, `family.rs`, `categories.rs`
- Wallets: CRUD dompet, tipe personal/shared, owner member; cek family-scoped pada query; activity log create/update? (2 log). Balance diambil dari ledger/free balance.
- Members: CRUD anggota family; query family-scoped; relasi wallet owner dibatasi FK restrict; activity log.
- Family: profil keluarga (name/currency/timezone), kategori, daftar activity, upload/delete/logo dan ikon PWA dinamis, manifest & service worker? (endpoint ikon/manifest). Upload logo: MIME allowlist (png/jpeg/webp), batas ukuran, simpan file, lalu `let _ = render_icons(...)` mengabaikan kegagalan decode/generate ikon; image crate decode tanpa batas dimensi eksplisit (decompression bomb tetap dibatasi 12MB file). Lihat M-06.
- Categories: list/create/validate; `update` tidak memvalidasi nama/kind seperti create (DB check kind menolak kind invalid; nama kosong lolos). `delete` mengecek pemakaian kategori secara **global** (`where category_id = $1` tanpa family_id) lalu archive/delete filtered family. UUID membuat dampak praktis kecil tetapi tetap isu scoping/query. Lihat M-11/L-15.

### 3.10 API `exports.rs`, `backups.rs`, `push.rs`
- Exports: job async (status pending/processing/completed/failed), cleanup job; format csv/xlsx/pdf; download hanya jika completed; activity log create. Frontend hanya sedikit memakainya dan tidak poll status (lihat M-07).
- Backups: create zip berisi `data.json` + checksum SHA-256 + `BACKUP_FORMAT_VERSION`; status completed; `expires_at = now() + 30 days`; download cek status completed; validate cek file/checksum/versi/data.json; restore wajib `confirm: true`, set `menage.restore='on'`, menghapus 14 tabel lalu insert via `json_populate_recordset(null::{table}, $1)` untuk 13 tabel. **`attachments` dihapus tetapi tidak pernah diinsert kembali; `activity_logs` tidak diikutsertakan; data `families` ada di dump tetapi tidak di-restore (nama/currency/timezone tetap); urutan insert/delete tidak menangani dependensi reversal secara eksplisit; tidak ada safety backup sebelum restore; tidak ada cleanup file backup kedaluwarsa (berbeda dari export).** Lihat H-05, M-08, M-12.
- Restore berjalan dalam satu transaksi DB (gagal → rollback, bagus) dan activity log `backup.restore` dicatat. `json_populate_recordset` dengan kolom `select *` rapuh terhadap perubahan skema di masa depan.
- Push: subscription management + test + notify due bills via web-push; endpoint manajemen subscription; kunci VAPID dari env; `notify_due` membaca bills dan mengirim notifikasi (log kegagalan dikelola). Tidak ada temuan kritis; pastikan error handling per-subscription tidak membocorkan detail.

---

## 4. Skema Database & Migrasi

`0001_init.sql` — 21 tabel + tabel push di migrasi 3:
`users`, `families`, `sessions`, `family_members`, `wallets`, `transaction_categories`, `transactions`, `ledger_accounts`, `ledger_entries`, `savings_goals`, `goal_allocations`, `recurring_transactions`, `recurring_executions`, `bills`, `bill_payments`, `attachments`, `activity_logs`, `settings`, `export_jobs`, `backup_records`; `0003_push_reminders.sql`: `push_subscriptions`.

Poin penting:
- `transactions`: status check (`draft|posted|reversed`), type check (`income|expense|transfer|adjustment|reversal`), unique `(family_id, idempotency_key)`, constraint `(transfer) = (transfer_wallet_id is not null)`, `(reversal) = (reversal_of is not null)`.
- Partial unique index `tx_reversal_once on transactions(reversal_of) where reversal_of is not null` — hanya melindungi reversal, bukan double-post.
- Trigger `ledger_entries_immutable()` memblok update/delete kecuali `menage.restore='on'`.
- `goal_allocations.amount > 0`, status check; `recurring_transactions` constraint amount/type/frequency/interval tetapi tidak ada constraint transfer target.
- FK umumnya `on delete cascade/restrict`; banyak tabel anak hanya FK global ke wallet/category/member tanpa jaminan family_id sama (lihat H-08).
- Tidak ada constraint keseimbangan ledger per transaksi di DB; keseimbangan hanya dijaga kode `ledger::post` (restore bisa memasukkan entry tidak seimbang tanpa pemeriksaan).
- Tidak ada cleanup untuk `attachments` yatim saat transaksi/rekaman dihapus atau restore.

---

## 5. Audit Frontend

### 5.1 Halaman
- `login`: form email/password, panggil `/auth/login`, redirect; tapi tidak ada penanganan redirect-after-login selain ke `/`; error ditampilkan. Tidak ada fitur lupa password/bootstrap (by design single admin).
- `page.tsx` (Dashboard): hero saldo keluarga/anggota (slider swipe), chips rentang waktu 1m/3m/1y/Semua, donut/bar chart, daftar transaksi, tagihan, goal. **Bug: chip "Semua" menghasilkan `from=""`, `to=""` sehingga parameter start/end tidak dikirim dan backend memakai default bulan berjalan** — "Semua" bukan seluruh waktu. Lihat H-06. Tanggal dihitung di browser dengan `toISOString()` UTC sehingga zona waktu lokal pengguna bisa menggeser batas hari.
- `add`: form tambah cepat. **Input amount `replace(/[^0-9.]/g,"")` menghapus tanda minus; validasi `Number(amount) > 0` menolak ≤ 0**, sehingga pilihan tipe `Penyesuaian` (adjustment) hanya bisa menambah saldo, tidak bisa mengurangi, padahal backend `ledger::post` mendukung amount negatif untuk adjustment. Lihat H-09. Pilih tipe transfer memunculkan wallet tujuan; kategori difilter tipe.
- `transactions`: daftar/filter/cari, modal edit, post, reverse, replace, bukti (uploadProof mati), halaman detail. Masalah: ganti filter tidak mereset halaman/offset sehingga bisa menampilkan halaman kosong; label status/tipe masih mentah Inggris (`draft`, `posted`, `reversed`); validasi amount edit juga menolak negatif (jika adjustment); tombol aksi tanpa konfirmasi? (perlu dicek, status utama).
- `wallets`: CRUD dompet, saldo/free balance, owner member; form modal.
- `members`: CRUD anggota; relasi family-scoped dari API.
- `goals`: CRUD goal, alokasi, release, arsip/tutup; progress fetch; API calls sesuai. "close" memakai PUT dengan payload lengkap goal.
- `bills`: CRUD tagihan, bayar, repeat monthly, status; date default dari browser.
- `recurring`: CRUD transaksi berulang, aktif/nonaktif, run now; validasi frontend terbatas (API update tidak memvalidasi).
- `reports`: filter rentang/tanggal, wallet/member/kategori, grafik arus kas/kategori, tabel; **tidak ada tombol export/print di halaman** meski backend menyediakan export; format IDR hardcoded di frontend (memakai Intl?), currency family tidak dipakai. Lihat L-16.
- `settings`: profil family (name/currency/timezone), kategori (tambah/edit/hapus), export form, backup create/list, change password, push notification subscribe, accent picker, activity list, logo upload. **Tidak ada UI restore/validate backup; setelah membuat export/backup daftar tidak auto-refresh/poll (harus reload); status job tidak live.** Lihat M-07. Timezone/currency disimpan tapi tidak memengaruhi tampilan/tanggal backend.
- `about`, `more`: statis/navigasi.

### 5.2 Komponen & Lib
- `Shell`: layout/sidebar/header; **`<Bell/>` dirender dua kali (baris 153 & 164) dan `ThemeToggle` beberapa instance dengan state tema terpisah** — Bell melakukan polling ganda, indikator/tema bisa tidak sinkron. Lihat L-01.
- `Modal`: overlay, escape/click close, focus tidak di-trap dan tidak ada pemulihan fokus; accessibility terbatas. Lihat L-02.
- `Charts`: SVG/Canvas chart buatan sendiri tanpa dependensi eksternal; aman dari XSS karena React text rendering.
- `Pwa`: registrasi service worker; promptinstall/update; offline page; `sw.js` cache statis + network-first untuk dokumen (sesuai commit terakhir), `manifest.webmanifest` dengan ikon dinamis dari backend (`/api/icons/...`). Tidak ada cache API di service worker (data selalu network).
- `Bell`: polling notifikasi/tagihan tiap interval (`setInterval`), dropdown; dipasang dua kali di Shell.
- `lib/api.ts`: fetch wrapper memakai credentials, CSRF token dari cookie, redirect ke `/login` saat 401, parsing JSON/error. Default method POST untuk body JSON; **tidak ada abort controller global**.
- `lib/accent.ts`: tema aksen via CSS variable/localStorage.
- `useLoad`: hook load async; kemungkinan respons lama menimpa respons baru (race) saat filter cepat berubah; error/loading basic. Lihat L-03.

### 5.3 PWA & Aset
- `public/sw.js` caching shell statis & fallback offline; update caching strategy sesuai commit terakhir.
- Ikon statis tersedia; backend `family.rs` bisa generate ikon PNG dari logo uploaded (manual PNG encoding) dan menyajikan `/api/icons/*` + manifest dinamis.
- `next.config.mjs`: `output: "export"`, `trailingSlash: true`, `images.unoptimized`.
- Next 15.5.4 React 19; tidak ada dependency UI eksternal.

---

## 6. Audit Deploy & Konfigurasi Server

- Nginx site `deploy/app.revaldi.cv.conf` (dan aktif di `/etc/nginx/sites-enabled`): port 80 (redirect/terraform?), `root /var/www/menage-money/frontend/out`, `client_max_body_size 25M`, `/api/` proxy ke `127.0.0.1:8081/` dengan header Host/X-Real-IP/X-Forwarded-For/X-Forwarded-Proto, timeout 120s; lokasi `/sw.js` no-cache, `/_next/static` immutable 1y; fallback `try_files ... /index.html`; header keamanan via snippet.
- Header keamanan (`deploy/menage-headers.conf` + snippet TLS): nosniff, X-Frame-Options DENY, Referrer-Policy, Permissions-Policy, COOP, CSP `default-src 'self'; img-src 'self' data: blob:; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'`, HSTS 1 tahun includeSubDomains. CSP memakai `unsafe-inline` untuk script/style (kebutuhan Next static, hardening rendah). Tidak ada header proteksi khusus API.
- `try_files ... /index.html` mengembalikan status 200 untuk path tak dikenal (soft-404, bukan 404) — L-07.
- Systemd `menage-money.service`: user/group www-data, EnvironmentFile backend/.env, restart always, `NoNewPrivileges`, `PrivateTmp`, `ProtectSystem=strict`, `ProtectHome`, `ReadWritePaths=/var/www/menage-money/data /var/www/menage-money/backend`. Direktori backend writable tidak diperlukan (hanya `data` yang dibutuhkan runtime) dan berisi `.env` serta binary, memperluas dampak jika proses dikompromikan — L-08.
- `.env` berisi `DATABASE_URL`, `SECURE_COOKIES`, bootstrap `ADMIN_PASSWORD`; rahasia tidak dicetak dalam audit. Tidak ada rate-limit nginx untuk `/api/auth/login` (hanya rate-limit in-app).
- Tidak ada CI/deploy script otomatis; git status bersih sebelum audit.

---

## 7. Daftar Endpoint API (dari `main.rs`)

Auth:
- `GET /health`
- `POST /auth/login`
- `GET /auth/me`
- `POST /auth/logout`
- `POST /auth/refresh`
- `POST /auth/change-password`

Transactions & attachments:
- `GET/POST /transactions`
- `GET/PUT/DELETE /transactions/{id}`
- `POST /transactions/{id}/post`
- `POST /transactions/{id}/reverse`
- `POST /transactions/{id}/replace`
- `POST /transactions/{id}/attachments`
- `GET /transactions/{id}/attachments` (list; terproteksi)
- `GET /attachments/{id}/download`

Wallets, members, categories, family:
- CRUD `/wallets`, `/members`, `/categories`
- `GET/PUT /family` (profil), logo upload/delete, `/activity`, `/icons/*`, manifest

Goals, bills, recurring:
- CRUD `/goals`, `GET /goals/{id}/progress`, `POST /goals/{id}/allocate`, `POST /goals/{id}/allocations/{alloc_id}/release`
- CRUD `/bills`, `POST /bills/{id}/pay`
- CRUD `/recurring`, `POST /recurring/run` (run now)

Reports:
- `GET /reports/summary`, `/reports/cashflow`, `/reports/categories`, `/reports/wallets`, `/reports/people`, `/reports/net-worth` (dan endpoint laporan lain yang terdaftar di router)

Exports & backups:
- `GET/POST /exports`, `GET /exports/{id}`, `GET /exports/{id}/download`
- `GET/POST /backups`, `GET /backups/{id}`, `GET /backups/{id}/download`, `POST /backups/{id}/validate`, `POST /backups/{id}/restore`

Push:
- `GET /push/key` (atau sepadan), `POST /push/subscribe`, `POST /push/unsubscribe`, `POST /push/test`, internal notify.

Catatan: semua route non-auth dilindungi extractor `AuthUser`; mutasi wajib CSRF.

---

## 8. Register Temuan

### High (9)

**H-01 — Fitur lampiran transaksi mati di UI (High)**
- Bukti: `frontend/app/transactions/page.tsx:183` mendefinisikan `uploadProof` tetapi tidak ada `<input type="file">`, tombol upload, daftar attachment, atau tautan download; `GET /attachments/{id}/download` tidak dipanggil frontend. Backend menyimpan `attachments` dan menyajikan download.
- Dampak: pengguna tidak bisa mengunggah/melihat bukti transaksi; data attachment tidak pernah dibuat; fitur inti (bukti) tidak berfungsi. Backup restore juga menghapus attachment (lihat H-05).
- Rekomendasi: tambahkan UI upload/list/download di halaman transaksi (atau hapus fitur jika tidak dipakai), dengan validasi tipe/ukuran.

**H-02 — Race condition double-post transaksi draft (High)**
- Bukti: `backend/src/api/transactions.rs:329-361` membaca baris `existing` di luar transaksi DB, cek hanya `status == "posted"` untuk early return; transaksi DB dimulai di baris 340; update status tanpa predikat status/lock; `ledger::post` insert entries tanpa lock pada transaksi yang sama. Unique index hanya melindungi `reversal_of`, bukan posting.
- Dampak: dua request `POST /transactions/{id}/post` bersamaan dapat membuat dua set ledger entries dan saldo ganda; `replace` juga menandai `reversed` tanpa row lock sehingga bisa konflik. Idempotency key hanya melindungi create, bukan post.
- Rekomendasi: di dalam transaksi DB, `SELECT ... FOR UPDATE` baris transaksi, cek status, update dengan `where status='draft'` dan periksa rows affected, atau unique constraint ledger per transaksi (mis. `(transaction_id, account_type)`/exclusion) dan tolak duplikasi.

**H-03 — Race condition pembayaran tagihan (High)**
- Bukti: `backend/src/api/bills.rs:174-260` cek `bill.status == "paid"` di luar transaksi DB (baris 185-187), transaksi DB dimulai baris 190; insert transaksi + ledger + `bill_payments` + update status tanpa `FOR UPDATE`/predikat status. `wallet_id` diambil langsung dari input (baris 195) tanpa cek family wallet. Tidak ada unique constraint pada `bill_payments.bill_id` per periode.
- Dampak: dua request bayar bersamaan mencatat dua expense + dua ledger + dua bill bulan depan; wallet dari family lain bisa terpakai.
- Rekomendasi: lock baris bill `FOR UPDATE`, update `where status != 'paid'` + cek rows affected, validasi wallet milik family, tambah unique constraint pembayaran per bill/periode.

**H-04 — Race & kebocoran alokasi goal (High)**
- Bukti: `backend/src/api/goals.rs:127-156`: `free_balance(...)` dihitung di luar transaksi DB, lalu `insert` alokasi terpisah; tidak ada lock atau transaksi DB pembungkus cek+insert. Pengeluaran biasa tidak memperhitungkan alokasi sehingga free balance dapat negatif.
- Dampak: dua alokasi bersamaan dapat melebihi free balance wallet; batas "dana tersedia" tidak dapat diandalkan untuk integritas.
- Rekomendasi: bungkus cek saldo + insert dalam satu transaksi dengan `SELECT ... FOR UPDATE` pada wallet/ledger account terkait; atau hitung ulang constraint via trigger/lock advisory; dokumentasikan/tegakkan aturan pemakaian dana goal saat expense.

**H-05 — Restore backup destruktif dan tidak lengkap (High)**
- Bukti: `backend/src/api/backups.rs:300-347`: restore menghapus 14 tabel termasuk `attachments` dan `activity_logs` (tidak termasuk loop delete? daftar delete mencakup attachments) lalu insert hanya 13 tabel via `json_populate_recordset`; `attachments` dan `activity_logs` tidak diinsert; `families` tidak di-restore; urutan FK/reversal tidak ditangani; tidak ada safety backup sebelum delete; tidak ada cleanup file backup kedaluwarsa.
- Dampak: data lampiran hilang permanen setelah restore (file yatim/missing), profil family tidak kembali ke kondisi backup, audit log hilang, restore skema lama bisa gagal atau menimbulkan data yatim; user tidak punya rollback jika restore salah (kecuali backup manual lain).
- Rekomendasi: sebelum restore buat safety backup otomatis + simpan; sertakan attachments (metadata + opsi file) atau dokumentasikan eksplisit; insert dengan urutan dependensi/disable trigger FK atau `session_replication_role`; validasi keluarga di dump; tambah cleanup backup kedaluwarsa; UI konfirmasi ganda.

**H-06 — Dashboard "Semua" tidak menampilkan semua waktu (High fungsional)**
- Bukti: `frontend/app/page.tsx:42-47` range `all` = `["",""]`; baris 81-83 hanya set `start`/`end` bila truthy, sehingga request mengirim tanpa parameter dan `backend/src/api/reports.rs:12-25` memakai default awal bulan–hari ini (UTC).
- Dampak: pengguna memilih "Semua" tetapi data terpotong bulan berjalan; laporan/grafik salah.
- Rekomendasi: untuk `all`, kirim rentang eksplisit (mis. `start=1970-01-01` atau parameter `all=true` yang ditangani backend), atau backend menganggap start/end kosong sebagai seluruh waktu.

**H-07 — Update recurring melewati validasi dan bisa meracuni scheduler (High)**
- Bukti: `backend/src/api/recurring.rs:100-140` update tidak memanggil validasi create; DB `recurring_transactions` tidak punya constraint transfer target; `run_due` baris 157-232 memilih due tanpa filter family dan memakai `?` di loop; insert transaksi transfer tanpa `transfer_wallet_id` melanggar constraint transactions; error menghentikan loop dan `next_run_date` tidak maju.
- Dampak: input update yang tidak valid (transfer tanpa wallet tujuan, referensi wallet/category/member family lain) dapat membuat scheduler gagal permanen dan memblokir semua transaksi berulang lintas family; data corup/cross-family refs.
- Rekomendasi: satukan validasi create/update (helper validasi), tambah constraint DB transfer target, validasi semua referensi family-scoped, tangani error per item (log & skip/advance) agar satu item tidak menghentikan batch; filter due per family; `created_by` ikuti user/family pemilik.

**H-08 — Validasi kepemilikan family hilang pada referensi di beberapa modul (High integritas lintas-tenant)**
- Bukti:
  - `bills.rs`: `create`/`update` tidak cek wallet/category family; `pay` memakai `input.wallet_id` langsung.
  - `goals.rs`: `owner_member_id` tidak cek family; update tanpa validasi owner/nama; `allocate` wallet divalidasi hanya via free_balance (0 untuk wallet lain, relatif aman untuk amount>0).
  - `recurring.rs`: create/update tidak cek wallet/transfer_wallet/category/member family.
- Dampak: user family A dapat mereferensikan UUID wallet/member/category milik family B (FK global lolos) → data family B bocor lewat join nama pada goal (owner_name), saldo/ledger lintas family tercipta di bawah `family_id` yang salah (akun ledger dibuat untuk wallet asing), dan scheduler mencatat transaksi memakai referensi asing. Meski saat ini single-family, skema dirancang multi-family.
- Rekomendasi: helper `assert_family_owns(wallet/category/member, family_id)` dipakai di semua create/update/pay; pertimbangkan FK komposit `(family_id, id)` atau RLS PostgreSQL; audit semua query insert/update referensi.

**H-09 — Penyesuaian negatif tidak bisa dibuat dari UI (High fungsional)**
- Bukti: `frontend/app/add/page.tsx:45` menolak `Number(amount) > 0` (error "Jumlah harus lebih dari nol."), dan baris 95 menghapus tanda minus lewat `replace(/[^0-9.]/g, "")`. Backend `ledger::post` mendukung amount negatif untuk `adjustment`, tetapi halaman tidak pernah mengirim nilai negatif; edit transaksi juga mengikuti pola validasi yang sama.
- Dampak: fitur "Penyesuaian" hanya bisa menambah saldo, tidak bisa mengurangi/mengoreksi kelebihan catat; pengguna terpaksa membuat transaksi expense palsu yang merusak laporan kategori.
- Rekomendasi: izinkan tanda minus khusus tipe `adjustment` (input `inputMode="decimal"`, sanitasi yang mempertahankan `-` di awal), validasi `amount != 0` untuk adjustment, dan tampilkan nilai negatif dengan benar di daftar/laporan.

### Medium (11)

**M-01 — Rate limit login mudah di-bypass & map tidak dibersihkan**
- Bukti: `backend/src/auth.rs:148-180`: key memakai header `X-Forwarded-For` mentah; nginx `app.revaldi.cv.conf` mengirim `X-Forwarded-For $proxy_add_x_forwarded_for` (mempertahankan nilai klien). `login_guard: HashMap` tidak pernah prune entry.
- Dampak: penyerang mengganti header untuk menghindari batas 10/menit (brute force password), dan mengirim banyak email/header unik untuk menumbuhkan memori server (DoS).
- Rekomendasi: gunakan IP dari `X-Real-IP` yang di-set nginx (atau `ConnectInfo`), jangan percaya XFF klien; bersihkan entry kadaluarsa berkala / batasi ukuran map; pertimbangkan rate limit per IP+akun terpisah dan di nginx (limit_req).

**M-02 — Reversal: tanggal entry & laporan tidak konsisten**
- Bukti: `transactions.rs:363-418` membuat reversal dengan `entry_date = current_date` dan transaksi `transaction_date = current_date`; transaksi asli di-set `reversed` permanen. `reports.rs` hanya menjumlahkan `status='posted'` dan `transaction_type IN ('income','expense')`. `ledger.rs` entry asli tetap ada (immutable).
- Dampak: laporan bulanan historis berubah retroaktif (transaksi asli hilang dari bulan lalu), baris reversal tidak pernah muncul di rekap bulanan; saldo ledger benar (entry asli + balik) tetapi audit/reporting monthly tidak menampilkan reversal. Pengguna tidak melihat jejak koreksi di laporan.
- Rekomendasi: putuskan kebijakan akuntansi yang konsisten: sertakan tipe reversal (atau filter berdasarkan pasangan reversal) di laporan, pertahankan tanggal asli atau tanggal reversal yang terdokumentasi, dan pastikan tanggal entry = tanggal transaksi reversal.

**M-03 — Timezone & currency family tidak dipakai**
- Bukti: `reports.rs:12-17` default tanggal memakai `Utc::now()`; `recurring.rs:157` `Utc::now()`; `bills.rs` `Utc::now()`; `frontend` memakai tanggal browser; kolom `families.timezone`/`currency` hanya disimpan/dibaca `/auth/me` dan tidak dipakai perhitungan tanggal/format uang (format IDR hardcoded di frontend).
- Dampak: untuk `Asia/Jakarta`, transaksi pukul 00:00–06:59 WIB tercatat di tanggal UTC sebelumnya; "hari ini"/jatuh tempo/rentang laporan bergeser; perubahan currency tidak berefek.
- Rekomendasi: gunakan `chrono_tz` dengan timezone family untuk default tanggal/jatuh tempo/scheduler; kirim tanggal eksplisit dari klien; format mata uang sesuai `currency`.

**M-04 — Backup: retensi & UI restore tidak ada; file menumpuk**
- Bukti: `backups.rs` membuat record `expires_at` 30 hari tetapi tidak ada task cleanup (hanya `api::exports::cleanup` di `main.rs:48`); frontend `settings/page.tsx` tidak punya tombol validate/restore dan tidak me-refresh status setelah create (`makeBackup` hanya POST lalu load list? status pending/processing tidak dipoll); export job juga tidak dipoll.
- Dampak: disk `data/backups` tumbuh tanpa batas; pengguna melihat status lama dan tidak bisa restore/validate dari UI; fitur backup/restore setengah jadi.
- Rekomendasi: tambah cleanup backup kedaluwarsa + hapus file; polling status job atau refresh otomatis; tombol validate/restore dengan konfirmasi; tampilkan checksum/ukuran/expiry.

**M-05 — Alokasi goal tidak mengikat pengeluaran (free balance bisa negatif)**
- Bukti: `ledger::free_balance` hanya `balance - sum(goal_allocations aktif)`; `transactions::create` tidak mengecek alokasi/free balance saat expense; `goals::allocate` hanya mengecek free balance saat alokasi.
- Dampak: pengguna dapat mengalokasikan dana lalu tetap membelanjakannya; laporan free balance negatif; tujuan tabungan tidak terlindungi.
- Rekomendasi: definisikan aturan bisnis: kurangi alokasi otomatis saat expense, tolak expense yang memakai dana teralokasi (dengan pengecualian), atau tampilkan peringatan; tegakkan di transaksi DB.

**M-06 — Validasi upload & gambar lemah**
- Bukti: `transactions.rs:532-577` allowlist MIME dari klien tetapi tidak cek magic bytes; file disimpan dengan ekstensi dari MIME; MIME dipakai ulang saat serve. `family.rs:136-150` upload logo hanya cek content_type klien, `let _ = render_icons` mengabaikan kegagalan decode/generate ikon, `image::load_from_memory` tanpa batas dimensi eksplisit.
- Dampak: file berbahaya (HTML/SVG tersamar) dapat disajikan dengan MIME berbahaya? allowlist membatasi jpeg/png/webp/pdf, tetapi polyglot/gambar rusak dapat lolos; logo invalid diterima tetapi ikon dinamis gagal/stale; decompression bomb berpotensi memakan memori (dibatasi 25MB upload).
- Rekomendasi: validasi magic bytes + decode gambar (limit dimension pixel), hanya simpan ekstensi yang ditentukan server, sajikan `Content-Disposition: attachment` atau `X-Content-Type-Options: nosniff` sudah ada; tangani error render_icons dengan menolak upload jika gagal.

**M-07 — Validasi update tidak konsisten (categories, goals, recurring)**
- Bukti: `categories::update` tidak memvalidasi nama/kind (create memvalidasi); `goals::update` tidak memvalidasi nama/target/owner/status; `recurring::update` tidak memvalidasi apa pun; create memvalidasinya. DB constraint menolak sebagian, tetapi error DB diteruskan sebagai 500 dan nama kosong lolos.
- Dampak: data tidak valid masuk (nama kosong), pengalaman error buruk (500 bukan 400), aturan bisnis hanya di create dan mudah dilewati via update.
- Rekomendasi: satu helper validasi dipakai create+update; konversi error constraint menjadi 400; validasi status enum di app.

**M-08 — Restore bergantung pada skema & tidak memulihkan semua dump**
- Bukti: `backups.rs` memakai `json_populate_recordset(null::{table}, $1)` dengan `select *` (rapuh terhadap perubahan kolom), urutan insert 13 tabel, tidak ada validasi relasi setelah insert; `families`/`attachments`/`activity_logs` tidak diinsert; `BACKUP_FORMAT_VERSION` konstanta tanpa handling migrasi versi lama.
- Dampak: backup lama bisa gagal atau salah kolom setelah migrasi; data tidak lengkap pulih; nilai setting/immutability bypass bergantung pada setting lokal.
- Rekomendasi: definisikan format backup versioning dan migrator; sertakan seluruh tabel atau tetapkan daftar eksplisit dengan dokumentasi; insert per kolom eksplisit; verifikasi integritas ledger (reconcile) setelah restore.

**M-09 (digabung ke M-02)** — lihat M-02.

**M-10 — Recurring monthly clamp ke tanggal 28 permanen**
- Bukti: `recurring.rs:147-150`: monthly/yearly memakai `date.day().min(28)`.
- Dampak: transaksi tanggal 29/30/31 bergeser menjadi 28 selamanya setelah bulan pertama; jadwal gaji/tagihan akhir bulan salah.
- Rekomendasi: simpan anchor day-of-month terpisah, atau hitung akhir bulan sesuai bulan target (clamp ke jumlah hari bulan berjalan) tanpa kehilangan hari asli.

**M-11 — `categories::delete` cek pemakaian global**
- Bukti: `categories.rs:87-92` `select exists(select 1 from transactions where category_id = $1)` tanpa `family_id`. Lalu update/delete memakai `family_id = $2` (aman dari hapus lintas family, tapi hasil cek bisa salah jika UUID dipakai family lain—UUID unik sehingga praktis tidak).
- Dampak: sangat rendah dengan UUID; tetap inkonsistensi scoping yang harus diperbaiki untuk konsistensi tenant.
- Rekomendasi: tambahkan `and family_id = $2` di query exists; arencanakan test multi-family.

**M-12 — Backup download & checksum tanpa verifikasi / audit trail minim**
- Bukti: `backups::download` hanya cek status completed lalu kirim file; checksum hanya divalidasi saat restore/validate; activity log mencatat create/restore, tetapi tidak ada log untuk download/exports download; banyak mutasi (update/delete wallets, members, bills, recurring, categories, goals update) tidak dilog di `activity_logs`.
- Dampak: investigasi insiden sulit, tidak ada jejak siapa mengunduh backup (data sensitif), perubahan master data tidak tercatat.
- Rekomendasi: log activity untuk semua mutasi dan download backup/export; verifikasi checksum saat download opsional; pertimbangkan enkripsi backup at-rest.

### Low (14 unik; L-13 digabung ke M-06, L-15 ke M-07)

- **L-01** Bell & ThemeToggle duplikat di `Shell.tsx:153-164`: dua instance `BellMenu` (polling ganda, state terpisah), `ThemeToggle` beberapa instance state tidak sinkron. Perbaiki render tunggal atau shared context.
- **L-02** `Modal.tsx` tidak menangkap fokus (focus trap), tidak mengembalikan fokus ke pemicu, aria-modal belum lengkap; aksesibilitas keyboard/screen reader terbatas.
- **L-03** `useLoad`/fetch tanpa AbortController; respons lama dapat menimpa state baru saat filter berubah cepat; error handling per-halaman tidak seragam.
- **L-04** `transactions/page.tsx`: perubahan filter tidak reset offset (hasil kosong), label status/tipe mentah Inggris, pencarian tanpa debounce, tombol aksi tanpa konfirmasi pada reverse/replace (perlu pastikan).
- **L-05** Dead code ringan: `uploadProof` (lihat H-01), `EQUITY_OPENING` warning, export/reports UI tidak lengkap.
- **L-06** Cakupan test minim: 4 unit test backend, tidak ada test API/DB/integration/frontend/E2E, tidak ada CI. Cargo test lulus.
- **L-07** Nginx `try_files ... /index.html` membuat URL tidak dikenal mengembalikan HTTP 200 (soft 404) alih-alih halaman 404.
- **L-08** Systemd `ReadWritePaths` mencakup seluruh `backend/` (yang berisi `.env` dan binary) padahal runtime hanya butuh `data/`; kurangi ke `/var/www/menage-money/data` agar least privilege.
- **L-09** `download_attachment` hanya `name.replace('"', "")` untuk `Content-Disposition`; nama dengan karakter kontrol/non-ASCII tidak disanitasi (berpotensi error header/500). Gunakan filename* RFC 5987 dan sanitasi.
- **L-10** `recurring::run_now` dapat dipicu user terautentikasi mana pun dan memproses scheduler seluruh family; single-family saat ini, beri batas/role saat multi-family.
- **L-11** Login email tak dikenal tidak menjalankan verifikasi Argon2 (timing enumeration); samakan cost dengan verifikasi dummy hash.
- **L-12** PDF exporter minim (ASCII/Helvetica, potong baris 115 char, tanpa wrap/gambar/Unicode map). Keterbatasan fungsional output.
- **L-13** (gabungan M-06) attachment/logo upload trust MIME.
- **L-14** Frequency `custom` pada recurring diperlakukan seperti daily; tidak ada UI/penjadwalan khusus.
- **L-15** `categories::update` tidak validasi (bagian M-07), plus tidak cek baris terdampak → 500 jika ID tidak ada.
- **L-16** Halaman Reports tidak punya tombol export/print; currency hardcoded IDR di frontend; format tanggal konsisten lokal browser vs backend UTC.

(L-13 digabung ke M-06, L-15 ke M-07; total Low unik 14.)

---

## 9. Hal Positif yang Terverifikasi

- Semua query SQL memakai bind parameter; tidak ditemukan string SQL yang menyisipkan input pengguna (hanya nama tabel/konstanta internal di `backups.rs`).
- Tidak ada `dangerouslySetInnerHTML` di frontend; rendering React meng-escape data; tidak ada penggunaan `eval`/`innerHTML` dengan data server.
- Password Argon2; session token hash SHA-256; cookie HttpOnly/Secure/SameSite; CSRF token wajib pada mutasi; session revocation saat change password; rate limit login ada (meski bisa di-bypass, M-01).
- Ledger double-entry dengan trigger immutability; reversal dilindungi partial unique index; idempotency key transaksi; create/posted/reverse konsisten dalam transaksi DB.
- Backup: checksum SHA-256, format version, validate endpoint, restore wajib `confirm: true`, berjalan dalam satu transaksi DB sehingga gagal → rollback.
- Header keamanan nginx lengkap (CSP, HSTS, XFO, nosniff, Referrer-Policy, Permissions-Policy, COOP); service systemd cukup diperkeras (`NoNewPrivileges`, `ProtectSystem=strict`, `PrivateTmp`, `ProtectHome`).
- Frontend build static export ringan tanpa dependensi UI berat; PWA sw/manifest/offline tersedia; `cargo test --offline` 4 test lulus.
- Pemisahan modul backend rapi (auth, ledger, exporters, api per domain); error type terpusat; CORS tidak dibuka berlebihan (same-origin via nginx).

---

## 10. Rekomendasi Prioritas

1. Perbaiki integritas data lebih dulu: H-02, H-03, H-04 (row lock/transaksi untuk post, bill pay, goal allocate), H-07 (validasi recurring + isolasi error scheduler), H-08 (helper family ownership di semua referensi).
2. Perbaiki restore/backup: H-05 + M-04 + M-08 (safety backup, attachments/families/logs, urutan FK, cleanup, UI restore/validate).
3. Perbaiki fitur pengguna rusak: H-01 attachment UI, H-06 "Semua", H-09 penyesuaian negatif; M-03 timezone/currency.
4. Keamanan/operasional: M-01 rate limit IP/cleanup, M-06 upload validation, M-12 audit log mutasi, L-08 systemd ReadWritePaths sempit.
5. Perbaiki konsistensi validasi update (M-07), laporan reversal (M-02), recurring tanggal akhir bulan (M-10), lalu tambahkan test API/DB + CI (L-06).

---

## 11. Verifikasi & Batasan Audit

- `cargo test --offline` dijalankan di `backend/`: 4 passed, 0 failed (setelah kompilasi; warning dead code `EQUITY_OPENING`).
- Pemeriksaan read-only; tidak ada perubahan file sumber yang dilakukan. File ini (`AUDIT-FULL-CODE-2026-12-18.md`) adalah satu-satunya artefak baru.
- Audit bersifat static review berdasarkan kode saat ini; tidak menjalankan load test konkurensi atau penetration test runtime. Temuan race condition disimpulkan dari alur kode/locking yang ada (tidak ada `FOR UPDATE`/predikat status pada jalur terkait).
- Konfigurasi server aktif diverifikasi terhadap file deploy di repo dan snippet nginx yang ada; nilai rahasia `.env` tidak dicantumkan.
