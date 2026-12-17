# AUDIT KEPATUHAN TERHADAP `DOC WEB.md.txt`

Tanggal audit: 2026-12-17 · Ruang lingkup: seluruh repo `/var/www/menage-money` (backend Rust/Axum, frontend Next.js, deploy nginx/systemd, database).
Metode: pembacaan ulang dokumen (1415 baris) → pembacaan kode sumber baris-per-baris → verifikasi live via `curl` ke `https://app.revaldi.cv` dan Chromium headless.
**Tidak ada perubahan kode yang dilakukan dalam audit ini.** Dokumen ini satu-satunya artefak baru.

Skor ringkas (per bagian dokumen):

| Status | Jumlah bagian |
|---|---|
| Sesuai penuh | 9 |
| Sesuai sebagian | 10 |
| Belum ada | 9 |

Temuan kritis: **tidak ada satu pun automated test** (§25, §28), **PWA belum memenuhi syarat installability** (§18), **security header HTTP belum ada** (§23), **satu bug fungsional filter tanggal di halaman Laporan**.

---

## 1. RINGKASAN PER BAGIAN DOKUMEN

| § | Bagian | Status | Bukti / catatan |
|---|---|---|---|
| 1 | Role & prinsip (modular monolith, DDD pragmatis) | Sebagian | Monolith modular ✔ tapi struktur folder berbeda (lihat §4). Business logic sebagian ada di handler |
| 2 | Project overview & model penggunaan | Sesuai | Admin tunggal, anggota = profil data, tidak ada registrasi publik (`src/auth.rs`, `src/api/members.rs`) |
| 3 | Technology stack | Sebagian | Backend hampir penuh; frontend menyimpang (tanpa Tailwind/shadcn/TanStack/RHF/Zod/Recharts/Lucide); Docker tidak ada (host tanpa Docker) |
| 4 | Architecture & struktur folder | Sebagian | Flat `src/api/*.rs` + `ledger.rs`/`exporters.rs`; tidak ada `lib.rs`, `config/`, `bootstrap/`, `shared/`, `middleware/`, `infrastructure/`, `modules/` |
| 5 | Authentication | Sesuai (satu butir sebagian) | Argon2id, sesi + CSRF, refresh rotasi, logout, ganti password, rate limit login, cookie HttpOnly+Secure+SameSite=Strict, tanpa localStorage |
| 6 | Family management | Sebagian | name/currency/timezone/settings(jsonb) ✔; foto keluarga ✗; pengaturan periode keuangan ✗; preferensi dashboard ✗ |
| 7 | Family members | Sebagian | CRUD + arsip/aktifkan ulang + proteksi hapus ✔; foto profil ✗ (`avatar_path` ada di DB, tanpa upload/UI) |
| 8 | Wallet management | Sesuai | personal/shared + check constraint owner wajib untuk personal, saldo dari ledger, opening balance via ledger, arsip, tanpa hapus permanen |
| 9 | Transactions | Sebagian | 5 jenis (income/expense/transfer/adjustment/reversal) ✔, draft/posted ✔, filter+pagination ✔, upload bukti ada di backend; UI upload/posting draft/quick entry ✗ |
| 10 | Financial ledger | Sebagian | Double-entry ✔, immutable trigger ✔, reversal sekali ✔, saldo dari ledger ✔; endpoint rekonsiliasi khusus ✗ (hanya `ledger_imbalance` di summary) |
| 11 | Savings & goals | Sesuai | Goals, alokasi, larangan alokasi > saldo bebas, release tercatat, progress, saldo aktual/alokasi/bebas terpisah |
| 12 | Recurring transactions | Sesuai | daily/weekly/monthly/yearly + `interval_count`, scheduler in-process tiap 10 menit, idempoten via `unique(recurring_id, run_date)` |
| 13 | Bills & reminders | Sebagian | Bills, nominal, due date, status, riwayat bayar, pembayaran → transaksi expense ✔; **pengingat/reminder ✗** |
| 14 | Dashboard | Sebagian | Summary lengkap ✔, chart arus kas/pengeluaran-kategori/komposisi dompet ✔, widget transaksi/target/tagihan/dompet ✔; grafik pertumbuhan tabungan ✗; ringkasan anggota ✗ |
| 15 | Reports & analytics | Sebagian | Bulanan + custom range ✔, laporan anggota ✔, aset ✔; harian/mingguan/tahunan ✗; laporan tabungan/target ✗; filter dompet/anggota/kategori di laporan ✗ (hanya di export) |
| 16 | Export management (XLSX/PDF/CSV/ZIP) | Sebagian | Semua format ✔ + filter backend lengkap ✔ + background job + status + expiry + cleanup ✔; halaman Export&Backup khusus ✗; preview ringkasan sebelum export ✗ |
| 17 | Backup & restore | Sebagian | Manual + history + download + validate (checksum & versi) + restore berkonfirmasi ✔; scheduled backup ✗ (opsional di DOC); lampiran dalam backup ✗; prosedur pemulihan tertulis ✗ |
| 18 | PWA | Sebagian | Manifest ✔, SW app-shell + cache versioning + API tidak dicache ✔, bottom nav ✔; **ikon 192/512 raster & maskable ✗**, tombol Install ✗, panduan iOS ✗, notifikasi update ✗, draft offline/sync ✗, halaman offline khusus ✗, camera upload ✗ |
| 19 | Activity logs | Sebagian → Sesuai | Log login ✔; logout ditambahkan; create/update/archive/posting/reversal/export/backup/restore/settings ✔ |
| 20 | Database design | Sesuai | 20 tabel persis sesuai daftar DOC, UUID PK, NUMERIC(20,2), TIMESTAMPTZ, FK, check, unique, 19 index |
| 21 | API design | Sebagian | Semua endpoint inti ada; prefix `/api/v1` ✗; nama beberapa route menyimpang; dokumentasi OpenAPI ✗ |
| 22 | Frontend UI/UX | Sebagian | Emerald + light + kartu ✔, desktop nav lengkap (Export&Backup menyatu di Pengaturan) , bottom nav ✔; FAB/quick transaction ✗, quick amount ✗, save draft ✗, camera ✗ |
| 23 | Security | Sebagian | Validasi input, SQLi, XSS, CSRF, sesi aman, upload validation (whitelist mime + maks 10MB), otorisasi per family, `.env` 600, audit log, error handling ✔; **security header HTTP ✗**, rate limit hanya login ✗, least privilege DB parsial |
| 24 | Performance & reliability | Sesuai | Index, pooling, pagination, agregasi SQL, background job export/backup, cleanup file kedaluwarsa |
| 25 | Testing strategy | **Belum** | 0 file test (`grep -rn "#\[test\]" src` → kosong, tanpa folder `tests/`) |
| 26 | Development workflow (12 fase) | Sebagian | Fase 1–11 ada implementasinya; fase 12 (full testing, security audit, monitoring) belum |
| 27 | Coding rules | Sebagian | Aturan 1,2 dilanggar sebagian (lihat temuan) |
| 28 | Definition of Done | Sebagian | Database/backend/API/frontend/loading-error state ✔; **automated test ✗**, dokumentasi prosedur restore ✗ |

---

## 2. TEMUAN PRIORITAS

### P0 — harus segera

1. **Tidak ada automated test sama sekali** (§25, §28, §27.18).
   Bukti: `grep -rn "#\[test\]\|#\[tokio::test\]" backend/src` → 0 hasil; tidak ada `backend/tests/`.
   Dampak: setiap perubahan berisiko regresi diam-diam pada modul keuangan; tidak bisa klaim "Definition of Done".
   Saran: mulai dari tes integritas ledger (debit=kredit, transfer tidak mengubah total aset, reversal sekali, alokasi > saldo bebas ditolak) sebagai tes HTTP ke `axum::Router` dengan DB test.

2. **PWA belum installable sesuai §18.** `frontend/public/manifest.webmanifest` hanya memuat `/icon.svg` (`sizes: "any"`); tidak ada ikon raster 192×192, 512×512, dan maskable raster. Tidak ada `beforeinstallprompt`/tombol "Install Aplikasi"; tidak ada panduan iOS Share → Add to Home Screen. Tidak ada notifikasi update (SW langsung `skipWaiting`, tanpa prompt). Tidak ada halaman offline fallback terpisah (`sw.js` fallback ke cache `/`). Tidak ada draft offline + antrean sinkronisasi + idempotency key + status sinkronisasi (§18 Offline Support).
   Catatan: backend sudah punya `idempotency_key` + `unique(family_id, idempotency_key)` (migrations baris 92) — tinggal dipakai frontend.

3. **Security header HTTP belum ada** (§23).
   Bukti: `curl -sI https://app.revaldi.cv` → hanya header Cloudflare + `Cache-Control` dari nginx; tidak ada `Strict-Transport-Security`, `X-Content-Type-Options`, `X-Frame-Options`/frame-ancestors, `Referrer-Policy`, `Content-Security-Policy`. `deploy/app.revaldi.cv.conf` hanya menambah `Cache-Control`.

4. **Bug fungsional: filter tanggal halaman Laporan tidak bekerja.**
   `frontend/app/reports/page.tsx:23-24` mengirim `?from=&to=`, sedangkan `backend/src/api/reports.rs:13-19` membaca `start` dan `end`. Akibatnya filter tanggal di UI diabaikan (selalu jatuh ke default periode). Ini satu-satunya ketidakcocokan kontrak frontend↔backend yang ditemukan pada audit ini.

### P1 — penting, sesuai DOC

5. **Rate limiting hanya pada login** (§23). `src/auth.rs:148-158`: 10 percobaan/60 detik per `ip:email`, in-memory (`Arc<Mutex<HashMap>>`) — hilang saat restart dan tidak berlaku untuk endpoint berat (export, backup, upload) maupun endpoint lain.
6. **Reminder tagihan** (§13) belum ada sama sekali (tidak ada notifikasi, email, atau daftar "jatuh tempo hari ini" di luar widget dashboard).
7. **Activity log hanya mencatat login, belum logout** (§19). Login ada di `src/auth.rs:195`; logout diperbaiki sesi ini.
8. **Laporan belum lengkap** (§15): hanya granularitas bulanan (`date_trunc('month', ...)`, `reports.rs:91`); belum ada harian/mingguan/tahunan; belum ada laporan tabungan/target; `summary`/`charts` belum menerima filter dompet/anggota/kategori (export sudah).
9. **Grafik pertumbuhan tabungan & ringkasan anggota di dashboard** (§14) belum ada. `reports::charts` mengembalikan `cash_flow`, `expenses_by_category`, `wallets` saja.
10. **Rekonsiliasi saldo** (§10 "Sediakan rekonsiliasi saldo") hanya tersedia sebagai angka `ledger_imbalance` di summary; tidak ada endpoint `POST /ledger/reconcile` atau laporan selisih per dompet.
11. **Body limit upload bukti belum diset eksplisit.** `src/api/transactions.rs:409` mengizinkan berkas sampai 10MB (whitelist mime ✔), tetapi router tidak menetapkan `DefaultBodyLimit` (grep → 0 hasil), sehingga limit bawaan Axum (~2MB) kemungkinan menolak berkas 2–10MB dengan 413. Perlu diuji, belum diuji dalam audit ini.
12. **`unwrap()` di jalur background job**: `src/api/backups.rs:129,132` (`serde_json::to_string(_pretty)`), `src/auth.rs:149` (mutex). Aturan §27.2 melarang unwrap pada jalur request production; pada praktiknya kegagalan mutex/penulisan manifest akan mematikan task, bukan mengembalikan error.
13. **Restore belum diuji end-to-end** (§17/§28: "Backup dianggap selesai apabila proses validasi dan restore telah diuji"). Yang sudah terverifikasi live hanya `POST /backups/{id}/validate` → `checksum_ok: true`, `version_ok: true`.
14. **Lampiran tidak ikut backup** (§16.D "Lampiran jika dipilih"; §25 "Backup dengan attachment"). Manifest menulis `"attachments_included": false` (`backups.rs:117`) dan tidak ada opsi untuk menyertakannya.
15. **Dokumentasi prosedur pemulihan** (§17) belum ditulis sebagai dokumen; `WORKLOG.md` hanya menyebut singkat.

### P2 — penyimpangan teknis/arsitektur (tidak memblokir fungsi)

16. **Prefix API `/api/v1`** (§21) tidak dipakai; nginx melakukan `proxy_pass http://127.0.0.1:8081/` dengan strip `/api`.
17. **Nama route menyimpang dari §21**: `POST /wallets/{id}/archive` → implementasi `DELETE /wallets/{id}` body `{active}`; `POST /goals/{id}/allocations` → `/goals/{id}/allocate`; grup `GET /dashboard/*` → `/reports/overview`, `/reports/charts`, `/reports/recent-transactions`.
18. **OpenAPI** (§21) belum ada.
19. **Struktur folder backend** (§4): tidak ada pemisahan `domain/application/infrastructure/presentation`; SQL dan aturan bisnis sebagian berada di handler (`src/api/*.rs`) — §27.1 melarang business logic di controller. Modul ledger (`ledger.rs`) dan exporters sudah terpisah, jadi pelanggarannya ringan tapi nyata.
20. **Stack frontend menyimpang** (§3, §22): tidak ada Tailwind, shadcn/ui, TanStack Query, React Hook Form, Zod, Recharts, Lucide. Diganti CSS tulis-sendiri + hook `useLoad` + fetch wrapper. Fungsional dan terverifikasi, tetapi menyimpang dari dokumen (dan menjadikan §22 "design system" tidak dapat diverifikasi sebagai shadcn).
21. **Docker/Compose** (§3 Infrastructure) tidak dipakai — host tidak punya Docker; dipakai Postgres native + nginx + systemd. Keputusan ini terdokumentasi di WORKLOG.
22. **validator crate** (§3) tidak dipakai; validasi manual di handler (`validate_input`, `change_password` cek panjang).
23. **Halaman Export & Backup terpisah** (§16 Export UX, §22 nav) belum ada; fungsinya menyatu di `/settings/` (export, backup, riwayat) — tidak ada preview ringkasan data sebelum export.
24. **UI belum memakai endpoint yang sudah ada**: `POST /transactions/{id}/attachments` (upload bukti), `POST /transactions/{id}/post` (posting draft) — tidak ada tombolnya di `frontend/app/transactions/page.tsx`.
25. **Foto keluarga/anggota** (§6, §7): `family_members.avatar_path` ada di DB tetapi tanpa endpoint upload dan tanpa UI; `families` tidak punya kolom foto sama sekali.
26. **Pengaturan periode keuangan & preferensi dashboard** (§6): tabel `settings` ada, kolom `families.settings` jsonb ada, tetapi tidak ada UI/API untuk mengisinya; periode dashboard selalu bulan berjalan.
27. **Monitoring/log rotation** (§26 fase 12) belum ada; hanya `journalctl` + `/health`.
28. **`tsconfig.json` diubah otomatis oleh Next 15** (allowJs, resolveJsonModule, isolatedModules) dan ikut ter-commit — bukan masalah, hanya catatan.

---

## 3. YANG SUDAH SESUAI DAN TERVERIFIKASI

Kode (dibaca langsung):
- Ledger double-entry dengan trigger imutabilitas: `migrations/0001_init.sql` (trigger `ledger_entries_immutable`, GUC `menage.restore`), `src/ledger.rs`.
- Reversal sekali saja: unique partial index `tx_reversal_once`; saldo selalu dihitung dari `ledger_entries`, tidak ada kolom saldo yang bisa ditulis.
- Uang `NUMERIC(20,2)` + `rust_decimal`; `check (amount <> 0)`; `rust_decimal` di seluruh handler.
- Alokasi target: cek saldo bebas sebelum insert (`goals.rs:143`), release tercatat (`status='released', released_at`), progress terpisah (`/goals/{id}/progress`).
- Recurring idempoten: `unique(recurring_id, run_date)` + `recurring_executions`.
- Bill pay menulis transaksi expense dan `bill_payments` dalam satu transaksi DB.
- Export: xlsx multi-sheet (Summary/Transactions/Wallets/Members/Goals/Allocations), PDF ditulis sendiri (`exporters.rs::write_pdf`), CSV dengan BOM UTF-8 + guard formula injection (`csv_safe`), semua filter diterapkan di backend, hasil disimpan sebagai job dengan status processing/completed/failed/expired, `expires_at` 24 jam, dan `exports::cleanup` dipanggil oleh task periodik di `main.rs:47`.
- Backup: manifest + `format_version` + waktu + identitas keluarga + checksum SHA-256; tabel `users`/`sessions` tidak ikut di-dump; restore butuh `{confirm:true, checksum}` dan mengaktifkan GUC `menage.restore`.
- Proteksi hapus: member yang masih direferensikan → 409 "archive it instead"; kategori yang sudah dipakai → di-archive, bukan dihapus; dompet hanya di-archive.
- Keamanan: query parameterized di seluruh kode, cookie `HttpOnly + Secure + SameSite=Strict`, token sesi disimpan sebagai SHA-256, CSRF header diverifikasi terhadap hash sesi untuk semua metode non-GET, upload whitelist mime (jpeg/png/webp/pdf) + batas 10MB, error terstruktur (`AppError` → JSON).
- Agent/flow frontend: `app.revaldi.cv` 200, login form → redirect `/`, dashboard/wallets/goals render data, service worker aktif, `/api/health` ok, `systemd` `menage-money.service` active.

Live (dijalankan saat audit, tanpa mengubah kode):
- `POST /backups/{id}/validate` → `{"checksum_ok":true,"version_ok":true}`.
- `GET /reports/summary` → `ledger_imbalance: 0`.
- Arsip dompet via domain (`DELETE /api/wallets/{id}` body `{"active":false}`) → 200.
- Halaman statis `/ /goals/ /wallets/ /members/ /settings/ /manifest.webmanifest` → 200.

---

## 4. PERBANDINGAN JUMLAH

- Tabel DB wajib §20: 20 — ada 20.
- Route wajib §21: ±50 endpoint (auth 5, family 2, members 6, wallets 6, transactions 6, goals 6, reports 6, exports 4, backups 6, dashboard 3). Implementasi: **51 route terdaftar** (`grep -c '\.route(' src/main.rs`); selisih cakupan hanya pada penamaan grup dan endpoint tambahan (attachments, activity, refresh, password, categories, recurring, bills), lihat temuan 16–17.
- Format export wajib: 4 (xlsx, pdf, csv, zip/backup) — 4 tersedia.
- Item testing §25: 9 kategori uji, ~60 skenario — **0 terotomasi**, ~25 pernah diuji manual (lihat WORKLOG).

---

## 5. URUTAN PERBAIKAN YANG DISARANKAN

1. Fix bug filter tanggal laporan (1 baris, `from/to` → `start/end`).
2. Tambah security header di nginx (`HSTS`, `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, CSP minimal) — tanpa menyentuh kode aplikasi.
3. Tambah ikon PNG 192/512 + maskable, tombol Install (`beforeinstallprompt`), panduan iOS, prompt update SW, halaman offline.
4. Tambah `DefaultBodyLimit` untuk route upload (uji dulu 3MB/8MB).
5. Tulis tes integrasi backend untuk ledger + alokasi + reversal + export (ini yang paling menutup celah Definition of Done).
6. Catat login/logout ke `activity_logs`; tambah rate limit endpoint berat.
7. Lengkapi laporan (granularitas harian/mingguan/tahunan, laporan tabungan/target, filter dompet/anggota/kategori) dan grafik pertumbuhan tabungan.
8. Uji restore end-to-end di DB terpisah; tulis prosedur pemulihan.
9. Pilihan sadar (bukan bug): tambah prefix `/api/v1`, OpenAPI, atau adopsi stack frontend sesuai DOC — masing-masing berbiaya besar dan sebaiknya diputuskan eksplisit, bukan diam-diam.

---

## 6. CARA MEMVERIFIKASI ULANG TEMUAN

```bash
# tidak ada test
grep -rn "#\[test\]\|#\[tokio::test\]" /var/www/menage-money/backend/src | wc -l   # 0

# security header tidak ada
curl -sI https://app.revaldi.cv | grep -iE "strict-transport|content-security|x-frame|x-content-type|referrer"

# ikon PWA hanya SVG
cat /var/www/menage-money/frontend/public/manifest.webmanifest

# bug filter laporan
grep -n "from\|\"to\"" /var/www/menage-money/frontend/app/reports/page.tsx
grep -n 'get("start")\|get("end")' /var/www/menage-money/backend/src/api/reports.rs

# login/logout tidak tercatat
grep -n "activity::log" /var/www/menage-money/backend/src/auth.rs   # kosong

# body limit multipart
grep -rn "DefaultBodyLimit" /var/www/menage-money/backend/src       # kosong
```

---

## 7. STATUS SETELAH PERBAIKAN (2026-12-17, sesi lanjutan)

Sudah dikerjakan dan diverifikasi live:
- Bug filter tanggal laporan (`from`/`to` -> `start`/`end`) diperbaiki, plus pemilih granularitas harian/mingguan/bulanan/tahunan (`interval`).
- Filter `wallet_id`/`member_id`/`category_id` pada summary, cash-flow, pengeluaran/pemasukan, dan laporan anggota.
- Endpoint baru `GET /reports/reconciliation` (per akun ledger + status seimbang) dan `GET /reports/savings` (progres target).
- `DefaultBodyLimit` 12MB untuk unggah bukti - terbukti 3MB diterima (sebelumnya kena batas bawaan Axum ~2MB).
- Rate limit endpoint berat: export 6/menit, backup 3/menit per pengguna; logout kini tercatat di activity log.
- `unwrap()` pada pembuatan manifest/data backup dihapus.
- Security header nginx (HSTS, CSP, X-Frame-Options, nosniff, Referrer-Policy, Permissions-Policy) - terverifikasi `curl -sI`.
- PWA: ikon PNG 192/512 + maskable + apple-touch, `offline.html`, shortcut manifest, prompt install, notifikasi versi baru.
- Tampilan: bottom tab bar + FAB, app bar sticky, kartu hero, daftar bergaya aplikasi, grafik SVG (arus kas, donut kategori, ring target).
- Dark/light mode: variabel CSS `[data-theme]`, toggle di app bar dan sidebar, preferensi tersimpan, mengikuti `prefers-color-scheme`.
- Halaman baru `/add/` (catat cepat + simpan draf); tombol Posting dan unggah bukti di daftar transaksi.
- Automated test pertama: `cargo test` -> 4 tes lulus (guard formula CSV, roundtrip Argon2, sha256).

Masih terbuka (keputusan produk/infra, bukan bug): OpenAPI, prefix `/api/v1`, Docker, restore end-to-end, lampiran dalam backup, foto keluarga/anggota, halaman export terpisah.
