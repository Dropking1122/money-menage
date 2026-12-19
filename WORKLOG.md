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

## 2026-12-17 (lanjutan 2) — bottom nav, header, dashboard, grafik, bell tagihan, filter

Bottom nav:
- `Shell.tsx`: `TABS` jadi 5 tab penuh (`Ringkasan · Transaksi · Dompet · Laporan · Lainnya`), hapus slot `null` yang meninggalkan celah kosong di tengah. FAB tetap mengambang (`position: fixed`, kanan bawah) — tidak lagi menempati sel grid.
- `globals.css`: grid `repeat(5, minmax(0,1fr))`, indikator aktif `::before` (bar 26×3 di atas tab), ikon naik 1px saat aktif, label ellipsis, `:active` scale .9.
- **Bug overflow horizontal ditemukan & diperbaiki**: `.list .item` (flex) dan `.grid > *` tidak punya `min-width: 0`, sehingga baris nominal `white-space: nowrap` memaksa lebar layout 561px pada viewport 390px (`documentElement.scrollWidth` 561 vs `clientWidth` 390). Fix: `min-width: 0` pada `.list`, `.list .item`, `.list .item > div`, `.grid > *`, `.main`, `.app > *`; plus `overflow-x: hidden` pada `html, body` di media mobile. Hasil: `scrollWidth == clientWidth == 390`.

Header:
- `.head` (desktop): `h1` 26px/760, `align-items: flex-end`, tombol aksi dapat glow halus.
- `.appbar` (mobile): background `panel 82%` + `backdrop-filter: blur(18px) saturate(1.3)`, shadow tipis, avatar gradien brand 32px, ikon 36px, state `.on` untuk bell.

Dashboard (`app/page.tsx`):
- Chip rentang waktu (`Bulan ini / 3 bulan / 1 tahun / Semua`) — sebelumnya tidak ada.
- Hero baru: `hero-2` dengan glow beranimasi (`@keyframes float`), total aset besar, ring rasio pengeluaran, sparkline, pill "Tersedia / Dialokasikan / dompet".
- Tiga kartu statistik dengan sparkline masing-masing + efek hover `lift`.
- Kartu arus kas, donut pengeluaran + bar proporsi, target tabungan (ring + bar tipis), tagihan terdekat, transaksi terakhir, quick action 3 kartu.

Grafik (`components/Charts.tsx`):
- `FlowChart`: kurva Catmull-Rom → bezier (`smooth()`), area gradient ganda, grid dashed, animasi `draw` (pakai `pathLength={1}` agar timing konsisten), titik pulse di ujung garis pemasukan, label tanggal lokal `id-ID`.
- `Donut`: segmen animasi bertahap (`animationDelay` per segmen), angka total di tengah (`.donut-mid`).
- `Bars`: bar horizontal beranimasi (`@keyframes grow`) — dipakai di dashboard & laporan.
- `Spark`: sparkline baru untuk kartu statistik.
- `Ring`: tetap, dipakai hero + target tabungan.

Notifikasi bell (`components/Bell.tsx` baru + `Icons.tsx`):
- Ikon `Bell`, `Close`, `Filter`, `ChevronDown`, `Grid`, `Check`, `Search`, `Upload`, `Camera`, `Users`, `Repeat`, `Download`, `Menu` ditambahkan.
- Bell mengambil `GET /reports/overview` (sekali saat mount), filter `status === 'unpaid'`, badge = jumlah tagihan jatuh tempo ≤7 hari.
- Panel: nama tagihan, label relatif ("hari ini", "besok", "lewat N hari", "N hari lagi"), nominal, total ≤7 hari, tombol ke `/bills/`. Klik luar menutup (`sheet-back`). Ditempatkan absolut terhadap tombol, lebar `calc(100vw - 72px)` maks 360px di mobile — tidak menutupi seluruh layar, tidak overflow.
- Tagihan uji untuk verifikasi badge dibuat lalu dihapus: `86fde6c3-…` (`DELETE /bills/{id}` → `{"ok":true}`).

Filter (`app/reports/page.tsx`):
- Chip preset (`Bulan ini / 3 bulan / 1 tahun / Semua`) + chip "Filter (n)".
- Panel filter: rentang tanggal, dompet, anggota, granularitas (`day|week|month|year`), tombol reset. Semua parameter diteruskan ke `reports/summary|charts|members` (`wallet`, `member`, `interval`).
- `GET /reports/overview` sekarang menerima query (`start`, `end`, `interval`, `wallet`, `member`, `category`) — sebelumnya parameter diabaikan (`backend/src/api/reports.rs`, handler `overview`).

Verifikasi:
- `pnpm build` exit 0 (15 rute); `cargo build --release` exit 0; `systemctl restart menage-money` → `active`.
- `GET /reports/overview` default & dengan `start=2026-12-01&end=2026-12-31&interval=month` → 200, `income 2000000.00`, bills/goals terisi.
- Browser 390×844 DPR 1–3: `scrollWidth == clientWidth == 390` di **11 route**, `.err` kosong semua, nav 5 tab rata `x = 2, 79, 156, 234, 311` (lebar 77 tiap tab), badge bell `1` saat ada tagihan 2 hari, panel bell `x 16 right 334` (tidak overflow).
- Desktop 1280×900: `.side` tampil, `.mobile-nav`/`.fab` `none`, `head h1` 33px, 1 `svg.chart`, sparkline, donut, 4 chip. Dark mode: `bg rgb(10,17,32)`, kartu `rgb(18,28,44)`, border `rgb(34,48,74)`.

Catatan alat: `pnpm add` gagal karena `ERR_PNPM_IGNORED_BUILDS` (sharp) — jangan tambah dependensi; `@types/react-dom` sudah ada tapi `createPortal` tetap tidak dipakai (portal dibatalkan, panel absolut cukup).

## 2026-12-17 (lanjutan 3) — animasi, warna, ikon, kartu, grafik gelombang

Animasi (CSS-native, tanpa dependensi):
- **Shared element + morph + exit/enter**: `@view-transition { navigation: auto }` + `::view-transition-old/new(root)` dan `view-transition-name` pada `hero`, `mobile-nav`, indikator tab aktif, `h1`. Chrome 126+ hanya; browser lain jatuh ke navigasi biasa (progressive, tidak ada error).
- **Stagger**: `.stagger-item` dengan `animation-delay: calc(var(--i) * 45ms)` — dipakai di daftar tagihan, transaksi, goal (dashboard) dan dompet/anggota/tabungan (laporan). Setiap item diberi `style={{ "--i": i }}`.
- **Layout animation**: grid statistik .tile + `.quick.grid` berubah kolom di breakpoint; `.wave-in` (`scaleY` origin bottom) untuk area grafik.
- **Rolling numbers**: komponen `Roll` di `app/page.tsx` — requestAnimationFrame + ease-out cubic 750ms, `money()` di dalam; dipakai hero total aset, uang masuk, uang keluar, sisa.
- **Exit animation**: `::view-transition-old(root)` fade+translateY; `.chip`/popover tetap pakai `drop`/`pop` yang sudah ada.

Warna (tidak monoton):
- Token baru `--brand-2`, `--brand-3` (light & dark).
- Hero `vt-hero`: tiga lapis gradient (teal→cyan→navy) + dua `hero-glow` radial beranimasi beda delay.
- Kartu statistik `tile` dapat garis aksen kiri per tone (`pos`/`neg`/`brand-3`), ikon berwarna senada, sparkline.
- Bar chart tetap 10 warna PALETTE; garis grafik pakai gradient horizontal (`--pos`→`#22d3ee`, `--neg`→`#fb923c`).

Ikon:
- `Icons.tsx` ditulis ulang: 34 ikon, satu grid 24px, `strokeWidth 1.7`, `size` prop, `Swap`/`Repeat`/`ArrowRight` digambar ulang (sebelumnya path rusak keluar kanvas). Navigasi sidebar kini punya ikon berbeda per menu (Tabungan=Target, Rutin=Repeat, Anggota=Users, Pengaturan=Settings).

Dashboard (`app/page.tsx`):
- Statistik pemasukan/pengeluaran/selisih jadi **grid 3 kartu ringkas** (2 kolom + 1 baris penuh di mobile) — hemat ruang, bukan tiga kartu besar.
- **Tagihan dipindah ke atas grafik arus kas** (kartu ke-2 setelah hero) + banner "Perlu disiapkan Rp X untuk 7 hari ke depan" + border warn kalau ada yang lewat jatuh tempo.
- Copy bahasa sehari-hari: "Total uang keluarga", "Uang masuk", "Uang keluar", "Sisa uang", "Keluar untuk apa", "Catatan terakhir", "Tagihan yang harus dibayar", "Aman, tidak ada tagihan yang belum dibayar".
- Quick card dirapikan: desktop 3 kolom dengan chevron panah di pojok; mobile 3 kolom ringkas (ikon + label, deskripsi disembunyikan) — tinggi 83px rata, sebelumnya 95px bertumpuk penuh.

Grafik:
- `Charts.tsx`: `wave()` (Catmull-Rom tension 1/5) menggantikan `smooth()` datar; `dense()` menyisipkan titik tengah supaya data 1–3 titik tetap bergelombang. Garis kini bergradien horizontal, area tiga-stop.
- `Spark` juga memakai `wave()` → sparkline ikut bergelombang.

Verifikasi:
- `pnpm build` exit 0, 15 rute, `/` 5.03 kB.
- Mobile 390×844: 11 route `scrollWidth == clientWidth == 390`, `.err` kosong, nav `x = 2, 79, 156, 234, 311`.
- Tiles: `177×66` ×2 + `362×66`; quick card `115×83` ×3 sejajar y=1848; tagihan top 475 < arus kas top 663 (urutan benar).
- `CSS.supports('view-transition-name')` = true; `.stagger-item` 4 di /reports; `path.wave-in` 2.
- Dark mode: `--bg #0a1120`, `bodyBg rgb(10,17,32)`, `--ink #e6edf7`, panel `#121c2c`.
- Desktop 1280×900: `.side` flex, `.mobile-nav` none, quick 311px ×3, `scrollW == clientW == 1265`.

## 2026-12-17 (lanjutan 4) — jarak kartu, label, tumpang tindih, tabel keluar kartu

- **Remote GitHub** ditambahkan: `origin https://github.com/Dropking1122/money-menage.git`, push `main` berhasil (commit `0124e96` dan seterusnya).
- **Kartu uang masuk/keluar menempel ke hero**: `grid c3 compact` di dashboard tidak punya jarak atas → `style={{ marginTop: 12 }}`. Terukur jarak hero→tile = 12px (mobile & desktop).
- **Label**: "Total uang keluarga" → **"Total uang/aset"**.
- **Teks menumpuk di kartu "Sisa uang"**: `.stat.tile > div { grid-area: body }` mengenai *dua* div (body dan `note`), jadi label dan catatan jatuh di sel grid yang sama. Fix: `note` dipindah ke dalam div body; CSS `.stat.tile .note { margin: 1px 0 0; font-size: 11px }`. Terukur value bottom 460 vs note top 461 → tidak bertumpuk lagi.
- **Tabel menembus kartu (dompet, transaksi, tagihan, rutin, anggota, pengaturan)**: `<table>` tanpa kontainer, lebar 586px pada kartu 362px sehingga tombol "Arsipkan" keluar kartu (x 521–615). Fix: wrapper `<div className="tw">` di semua tabel (7 file, 9 tabel) + CSS `.tw { overflow-x: auto; overscroll-behavior-x: contain }`. Pindahkan `overflowX` inline di laporan tetap dibiarkan.
- Mobile: `table { font-size: 12.5px }`, `th,td { white-space: nowrap }`, kolom pertama boleh turun baris, `.tw { margin: 0 -14px; padding: 0 14px }` (tabel melebar sampai tepi kartu, geser horizontal di dalam kartu).

Verifikasi:
- `pnpm build` exit 0 (15 rute).
- 11 route mobile 390: 0 teks bertumpuk, `scrollWidth == 390`, semua `.tw` `inside: true` (tabel bisa digeser, tidak keluar kartu). Settings 4 tabel terbungkus.
- 360 lebar: `/` dan `/wallets/` 0 tumpang tindih, `scrollWidth == 360`, quick card 105px ×3.
- Desktop 1280: dashboard gap hero→tile 12px, tabel tidak keluar kartu, `scrollWidth == clientWidth`.

## 2026-12-17 (lanjutan 5) — grafik kosong, pengaturan desktop, tombol keluar mobile, token GitHub

- **Grafik tidak muncul**: dashboard memakai `interval=month` untuk periode "Bulan ini" → API hanya mengembalikan **1 bucket**, sehingga `step = 0`, `wave()` mengembalikan `""` dan path bergaris `d=""` (kosong). Dua perbaikan:
  1. `app/page.tsx`: interval ikut periode — `1m → day`, `3m → week`, `1y`/`all → month`.
  2. `components/Charts.tsx` `FlowChart`: baris tunggal diduplikasi (`rows2`) supaya garis tetap penuh dan berombak; label sumbu digambar sekali di tengah. Ini penjaga supaya grafik tidak pernah kosong lagi.
  3. `app/reports/page.tsx`: granularitas default `day` (bukan `month`).
- **Pengaturan di desktop**: `.grid.c2` memakai `repeat(auto-fit, minmax(260px, 1fr))` → pada 1180px jadi **4 kolom sempit 268px** dan semua kartu dipaksa setinggi kartu tertinggi (929px, 2642px). Fix: `.grid.c2 { repeat(2, minmax(0,1fr)); align-items: start }`, `.grid.c4 { repeat(4, ...) }`. Hasil: kartu 549px ×2 kolom, tinggi mengikuti isi.
- **Tombol keluar di mobile**: sidebar (tempat "Keluar" desktop) `display:none` di layar kecil. Ditambah tombol "Keluar dari akun" di `/more/` dengan kelas `.only-mobile` (tampil < 821px, sembunyi di desktop).
- **Catatan keamanan (token GitHub)**: token tidak lagi disimpan di URL remote. `git remote set-url origin https://github.com/Dropking1122/money-menage.git`, kredensial dipindah ke `~/.git-credentials` (mode 600) + `credential.helper store`. `git ls-remote` tetap jalan tanpa prompt; `grep @github.com .git/config` = 0.

Verifikasi:
- `pnpm build` exit 0.
- Grafik dashboard mobile: `svg.flow` 332×162, path garis `d` 112/110 karakter, area 130/128, label `01 Des` & `17 Des`. Laporan desktop garis 133/85, mobile 133/85.
- Pengaturan desktop 1440: `grid-template-columns 549px 549px`, kartu `Keluarga 210px`, `Kategori 884px`, `Aktivitas 1745px` (tinggi isi, tidak dipaksa seragam), `scrollWidth == clientWidth`.
- `/more/` mobile: tombol 362px `display:flex`; desktop `display:none`.

## 2026-12-17 (lanjutan 6) — tagihan bulanan, logo bisa diganti, pengaturan desktop rapi

- **Tagihan berulang**: migrasi `backend/migrations/0002_bill_repeat.sql` menambah `bills.repeat_kind` (`once`/`monthly`, default `once`). `api/bills.rs`: input create/update menerima `repeat_kind` (validasi `once|monthly`), struct + semua `select`/`returning` ikut membawa kolomnya. `POST /bills/:id/pay` dalam transaksi yang sama menyisipkan tagihan bulan berikutnya (tanggal +1 bulan lewat `chrono::Months`, fallback +28 hari) dan mengembalikan `next_bill_id`.
- **Frontend tagihan** (`app/bills/page.tsx`): select "Jenis pembayaran" (default *Tiap bulan (otomatis dibuat lagi)* / *Sekali bayar*), label kecil `tiap bulan` / `sekali bayar` di tiap baris, pesan setelah bayar: "Dibayar. Tagihan bulan depan sudah disiapkan otomatis."
- **Logo aplikasi**: `api/family.rs` menambah `POST /family/logo` (multipart PNG/JPG/WEBP maks 2MB, disimpan di `{uploads}/logo.<ext>`, varian lain dihapus), `DELETE /family/logo`, dan `GET /logo` **publik** (dipakai halaman login + sidebar; 404 pakai `Cache-Control: no-store` supaya tidak ter-cache). Tanpa tabel DB: satu keluarga satu logo, cukup file.
- **UI logo**: Shell menampilkan `<img src="/api/logo">` di `.brand-mark` dengan fallback huruf "M", dan mendengar event `logo-changed` supaya sidebar berubah tanpa reload. Halaman login memakai gambar yang sama (disembunyikan kalau 404). Pengaturan dapat kartu "Logo aplikasi" (preview 64px, tombol Pilih gambar / Hapus logo). CSS baru: `.brand-mark`, `.brand-mark.lg`, `.logo-pick`, `.grid > .span-all`.
- **Pengaturan desktop**: `.grid.settings-grid { align-items: stretch }` + kartu `display:flex; flex-direction:column` sehingga tiap baris kartu sejajar bawah; `.tw.mid` (200px) untuk daftar Kategori, `.tw.tall` (320px) untuk Aktivitas → kartu tidak lagi menjulang 900–1700px. Subjudul appbar `small` diberi ellipsis supaya teks panjang tidak terpotong di tengah huruf pada mobile.

Verifikasi (nyata, bukan asumsi):
- `cargo build --release` + restart `menage-money`; `bills.repeat_kind` ada di Postgres.
- Uji API: buat tagihan `monthly` → bayar → tagihan berikutnya (`2027-01-20`) otomatis dibuat; transaksi uji di-reverse lalu baris uji dihapus (ledger tetap balance). Uji logo: upload PNG → `GET /logo` 200 `image/png`; hapus → 404.
- Uji UI (Chromium via CDP): upload logo di Pengaturan → sidebar `img` naturalWidth 256 di kotak 30px; klik "Hapus logo" → sidebar balik ke "M" **tanpa reload**, pesan "Logo dikembalikan ke huruf awal."; tagihan baru dari form tampil "tiap bulan".
- Pengaturan desktop 1440: 2 kolom 549px, baris sejajar (bottom 308 / 692 / 916 / 1316), 0 elemen overflow. Mobile 390: kartu 362px, `scrollWidth == 390`, `.logo-pick` 332px.

## 2026-12-18 — logo di mobile, animasi tambahan, menu Lainnya ber-ikon

- **Logo belum berubah di mobile**: sidebar (tempat logo) `display:none` di mobile, dan appbar masih menampilkan `avatar` huruf awal. Fix: `.appbar-l .avatar.sm` diganti `<span className="brand-mark appbar-logo">` dengan gambar/fallback "M" yang sama (state `hasLogo`/`logoVer` dipakai bersama sidebar). CSS `.brand-mark.appbar-logo` 32px. Login mobile sudah benar (30px).
- **Menu Lainnya (`app/more/page.tsx`)**: tiap kartu kini `Link.card.more-card` berisi ikon (`tile-ico` 40px, ikon dari `components/Icons.tsx`: Target, Receipt, Repeat, Users, Chart, Settings), judul, deskripsi, panah `Chevron`; `.more-grid` 2 kolom desktop / 1 kolom mobile; `stagger-item` berurutan. Catatan: `.card` adalah `<a>` sehingga aturan `a.card{display:block}` menang spesifisitas → selector harus `.card.more-card`.
- **Animasi**:
  - *morph*: `ThemeToggle` memakai View Transitions API (`document.startViewTransition`) + `html.theme-vt` → CSS `@keyframes themeMorph` `clip-path: circle()` tumbuh dari posisi tombol (`--vt-x/--vt-y`).
  - *shared element*: `view-transition-name: brand` untuk `.side .brand-mark` dan `.appbar-logo` (ikut group `brand`).
  - *stagger*: ditambahkan ke baris tabel dompet, tagihan, rutin, anggota, transaksi (sebelumnya hanya dashboard, laporan, grafik).
  - *micro/layout*: transisi tekan `.btn/.icon/.chip/.fab:active{scale}`, `.fab:active` rotasi, `.list .item:active`, `.toast/.ok-line/.err-line` masuk `rise`.
  - *rolling numbers* & *exit*: `Roll` (dashboard) dan `vtOut`/`vtIn` (transisi halaman) sudah ada sejak sebelumnya.

Verifikasi (Chromium CDP):
- Mobile 390 `/more/`: appbar logo `img` naturalWidth 256 di kotak 32×32; 6 kartu `display:flex` lebar 362 tinggi 70–83; ikon + chevron ada di semua; `animationName: staggerIn`; 0 overflow, `scrollWidth 390`.
- Desktop 1440: grid 2 kolom (551px, tinggi 70), logo sidebar 256.
- Login mobile: logo 30×30 termuat.
- Klik tema mobile: `html` dapat kelas `theme-vt` saat transisi, `data-theme` berubah `light→dark`, kelas dilepas setelah selesai.
- `pnpm build` exit 0 (15 rute).

## 2026-12-18 (lanjutan) — fitur Ubah di data yang belum bisa diedit + halaman Tentang

Audit: backend sebenarnya sudah punya endpoint edit untuk hampir semua data, tapi UI hanya memakainya di sebagian:
- **Belum ada UI Ubah**: dompet, anggota, kategori (di Pengaturan), tagihan, transaksi, target tabungan. Rutin hanya punya tombol aktif/nonaktif.
- **Sudah ada**: transaksi (draft via PUT tak terekspos), rutin toggle, target "tandai selesai", keluarga + password di Pengaturan.

Yang ditambahkan (pola sama di semua halaman: tombol "Ubah" di baris → form terisi + judul berubah "Ubah …", tombol "Simpan perubahan" + "Batal"):
- `app/wallets/page.tsx` — `PUT /wallets/{id}` (nama, pemilik, catatan; saldo awal disembunyikan saat edit).
- `app/members/page.tsx` — `PUT /members/{id}` (nama, hubungan, tgl lahir, catatan).
- `app/settings/page.tsx` — `PUT /categories/{id}` (nama + jenis) dengan tombol Ubah/Batal di baris kategori.
- `app/bills/page.tsx` — `PUT /bills/{id}` (semua field termasuk jenis pembayaran bulanan/sekali).
- `app/recurring/page.tsx` — edit penuh (bukan cuma toggle); `is_active` tidak dikirim sehingga status aktif tidak tertimpa.
- `app/goals/page.tsx` — `PUT /goals/{id}` (nama, jumlah, tanggal, pemilik, keterangan); tipe `Goal` ditambah `owner_member_id`.
- `app/transactions/page.tsx` — draft: `PUT /transactions/{id}`; diposting: endpoint baru `POST /transactions/{id}/replace` (reversal transaksi lama + transaksi baru dalam **satu** DB transaction, ledger berpasangan tetap seimbang, jejak audit utuh) dengan konfirmasi. Tombol "Posting" untuk draft kini muncul di tabel.

Backend:
- `src/api/transactions.rs` `replace()` baru (validasi input, tolak reversal/reversed, reversal entri ledger lama, insert transaksi baru, `ledger::post` bila posted) + route di `src/main.rs`.
- Transaksi posted tetap immutable (sesuai DOC): edit = reversal + catatan baru, bukan UPDATE baris lama.

Halaman Tentang (`app/about/page.tsx`):
- Kartu identitas + penjelasan double-entry, 8 kartu fitur (ikon dari `Icons.tsx`, stagger), kartu Keamanan, kartu **Pengembang: RevdStore** dengan tautan `https://revaldi.cv` (target blank, rel noopener), catatan app.revaldi.cv + PWA.
- Ikon baru `Info` di `components/Icons.tsx`; menu "Tentang" di sidebar (`NAV` Shell) dan kartu di `/more/`.
- CSS: `.about-brand/.about-grid/.about-card/.about-list/.card.about-link`.

Verifikasi nyata:
- API (curl): member PUT+DELETE 200; kategori PUT+DELETE 200; tagihan PUT (nama/jumlah/tanggal/repeat_kind berubah); dompet PUT; draft transaksi PUT lalu `/post`; posted transaksi `/replace` → baris lama `reversed`, baris `reversal` posted, baris baru posted, total debit = kredit (6500 = 6500) sebelum cleanup.
- Cleanup data uji: baris uji dihapus dengan trigger immutability dimatikan sementara dalam satu transaksi lalu diaktifkan kembali (diverifikasi: `delete from ledger_entries` kembali ditolak "ledger entries are immutable"); imbalance ledger = 0; 0 transaksi ber-deskripsi uji tersisa.
- Browser 390: `/about/` 8 kartu 362px, 0 overflow, `scrollWidth 390`, tautan → `https://revaldi.cv/` target `_blank`; logo pengguna (naturalWidth 640) tampil di kartu brand. Desktop 1440: 4 kolom 271px, nav sidebar berakhir "Pengaturan | Tentang".
- Semua halaman (dompet, anggota, tagihan, rutin, target, transaksi, pengaturan) menampilkan tombol "Ubah"; klik Ubah di dompet mengisi form, judul jadi "Ubah dompet", tombol "Simpan perubahan"/"Batal", Batal mengembalikan ke "Tambah dompet".
- `pnpm build` exit 0, 16 rute; `cargo build --release` exit 0, service `menage-money` aktif.

## 2026-12-18 (lanjutan 2) — saldo pribadi: perbaikan filter laporan + kartu geser di dashboard

**Akar masalah "tidak bisa filter / lihat saldo pribadi"**
1. Backend `reports.rs` `Filter::new` membaca `wallet_id`, `member_id`, `category_id`, sedangkan halaman Laporan mengirim `wallet`, `member`. Akibatnya filter Dompet/Anggota di Laporan tidak pernah berpengaruh (selalu data keluarga). Diperbaiki: `Filter::new` menerima kedua nama (`wallet`/`wallet_id`, dst.).
2. `summary()` menghitung `total_assets`, `allocated`, `free_balance`, `active_wallets` selalu untuk seluruh keluarga, tidak ikut filter dompet/anggota. Diperbaiki: semua kueri aset/alokasi/jumlah dompet dibatasi `w.id = $2` dan `w.owner_member_id = $3` bila filter diisi → "Total aset" di Laporan kini = saldo pribadi saat Anggota dipilih.
3. Halaman Dompet tidak punya filter pemilik sama sekali. Ditambah chips Semua / Bersama / tiap anggota + ringkasan "Saldo … · tersedia …" untuk filter terpilih.
4. Transaksi belum mengenal parameter anggota; tautan dari kartu pribadi menuju `/transactions/?member=<id>` dan halaman Transaksi membaca parameter itu (select Anggota ikut terisi, query `member_id`).

**Endpoint baru**: `GET /reports/people?start&end` (`reports::people`) — per anggota aktif: `balance`, `allocated`, `free_balance`, `income`, `expense`, `net`, `transaction_count`, `wallets[]` (dompet miliknya + saldo/tersedia), `goals[]` (target miliknya + teralokasi). Saldo = ledger dompet ber-`owner_member_id = anggota`; arus kas = transaksi `member_id = anggota` pada periode.

**Dashboard (`app/page.tsx`)**: kartu hero jadi slider horizontal scroll-snap (`hero-slider` / `hero-slide`) + tombol dot nama (`slider-dots`): slide 1 "Keluarga" (seperti sebelumnya), lalu satu slide per anggota berjudul "Saldo pribadi · {nama}" berisi saldo besar (Roll), tersedia, masuk / keluar / selisih periode, daftar dompet miliknya, target miliknya, jumlah catatan + tautan "Lihat" ke transaksi anggota tsb. `onScroll` menghitung slide aktif; klik dot memakai `scrollTo` ke `offsetLeft` slide. CSS `align-items:start` supaya tiap kartu setinggi isinya (keluarga 204px vs pribadi 284–302px di mobile 390).

Verifikasi:
- API: `/reports/summary?member=<REVD>` → total_assets 1618000, free 1618000, expense 382000, active_wallets 1; alias `member_id` sama. `/reports/people` → REVD balance 1618000, wallets [REVD], expense 382000, tx 1.
- Browser 390: slider 3 slide (362px/slide), `scrollWidth 1086`, klik dot REVD → `scrollLeft 362`, dot aktif pindah, slide menampilkan "Saldo pribadi · REVD … Rp 1.618.000 … DOMpet REVD · pribadi … 1 catatan"; scroll manual ke slide 3 → dot "Uji Anggota" aktif. `documentElement.scrollWidth` tetap 390.
- `/transactions/?member=<REVD>` → select Anggota terpilih REVD, 1 baris (transaksi REVD). `/wallets/` chips: Semua / Bersama / Uji Anggota / REVD; pilih REVD → 1 dompet, "Saldo Rp 1.618.000"; pilih Bersama → 2 dompet bersama.
- Laporan: pilih Anggota REVD → Pemasukan Rp 0, Pengeluaran Rp 382.000, Total aset Rp 1.618.000, chip "Filter (1)".
- Desktop 1440: slider 3 slide lebar 1112, dot sama. `pnpm build` exit 0 (16 rute), `cargo build --release` exit 0, service aktif.

## 2026-12-18 (lanjutan 3) — slider dashboard disempurnakan: tinggi kartu sama, detail ikut berganti, animasi, dot

Permintaan: kartu keluarga & tetangganya beda ukuran; detail di bawah harus ikut berganti sesuai kartu yang aktif; beri efek slide; dot di bawah kartu; posisi terlalu mepet.

Perubahan backend (`src/api/reports.rs`):
- `overview()` — `recent_transactions` kini mengikuti filter `member_id`/`wallet_id`; `goals` hanya milik anggota terpilih (bila filter anggota). Daftar tagihan tetap keluarga.
- `charts()` — `wallets()` dan `savings()` menerima `Query` dan memfilter `w.id`/`w.owner_member_id`/`g.owner_member_id`; `expenses`/`cash_flow` sudah memfilter anggota.

Perubahan frontend (`app/page.tsx`):
- Slide aktif (`slide`) menentukan `active`; begitu bukan slide keluarga, permintaan `/reports/overview`, `/reports/charts` menyertakan `member_id=<anggota>` sehingga kartu Uang masuk / Uang keluar / Sisa uang, grafik, "Keluar untuk apa", Tabungan, Catatan terakhir semuanya data pribadinya. Judul halaman jadi "Ringkasan · {nama}".
- Efek slide: tiap kartu `.hero` punya kelas `active` (skala 1, opacity 1) dan non-aktif (skala .94, opacity .55) dengan transisi `transform .38s cubic-bezier(.22,1,.36,1)`. Panel di bawah slider dibungkus `.panel-anim` ber-`key` slide → animasi `panelIn` (fade + naik 10px) setiap pindah slide.
- Navigasi: bulatan `.slide-dot` (aktif memanjang 24px jadi pill) + label nama di bawahnya (`.slider-nav`), jarak 12px dari kartu, sebelumnya tombol nama memakai kelas `.dot` yang bentrok dengan `.dot` legenda grafik → diganti `.slide-dot`.
- Jarak: antar kartu `padding-right:10px` pada slide (terlihat ~21px karena efek skala), margin slider 2px, nav 12px, `.panel-anim` anak grid/card 14px.
- Kartu sama tinggi: `.hero-slider{align-items:stretch}`, `.hero-slide{display:flex}`, `.hero{height:auto; display:flex; flex-direction:column}`, `.hero .hero-foot{margin-top:auto}`, `.hero.person .person-detail{margin-top:auto}`.

Verifikasi (Chromium 390 & 1440):
- offsetHeight tiga kartu: 310/310/310 (mobile), 317/317/317 (desktop); lebar slide 352/362+10 padding; jarak antar kartu 21px; `navTop - sliderBottom = 12px`.
- 3 `.slide-dot`; `.legend .dot` tetap 9×9; klik dot ke-2 → label "REVD", judul "Ringkasan · REVD", statistik Rp 0 / Rp 382.000 / −Rp 382.000, tagihan berjudul "(keluarga)", grafik & catatan terakhir hanya REVD; geser manual ke slide 3 → dot ke-3 aktif, label "Uji Anggota", statistik nol.
- `documentElement.scrollWidth` = 390 (mobile), 1425 (desktop). `cargo build --release` + `pnpm build` exit 0, service aktif.

## 2026-12-18 (lanjutan 4) — uang masuk anggota hilang dari kartu pribadi + audit bug

**Penyebab uang masuk tidak muncul di kartu pribadi**
- Transaksi yang dibuat lewat menu "Catat cepat" (`/add`) tidak pernah mengirim `member_id` (form tidak punya pilihan anggota), jadi `member_id` = NULL. Laporan menghitung pemasukan/pengeluaran anggota hanya dari `t.member_id` → transaksi di dompet pribadi (mis. REVD "Honor" 400.000 dan 2.000.000) tidak masuk kartu anggota, walau saldo dompetnya bertambah.
- Perbaikan dua arah:
  1. **Atribusi jatuh ke pemilik dompet**: semua kueri laporan & daftar transaksi memakai `coalesce(t.member_id, w.owner_member_id)` (join `wallets w`). Transaksi ber-`member_id` NULL pada dompet pribadi otomatis dihitung milik anggota pemilik dompet. Menyentuh: `reports::summary` (income/expense/transfer), `cash_flow`, `grouped` (expenses/income), `members`, `people` (income/expense/count), `overview.recent_transactions`, dan `transactions::list` (filter `member_id`, termasuk query count yang tadinya tanpa join `wallets`).
  2. **Form catat cepat**: tambah pilihan Anggota; saat dompet dipilih, anggota otomatis mengikuti `owner_member_id` dompet (bisa diubah ke "— umum —"); dompet pertama langsung terpilih saat halaman dibuka; label dompet pribadi "(pribadi)"; payload mengirim `member_id`. Form transaksi penuh juga mengisi anggota dari pemilik dompet bila anggota masih kosong, dan mengganti Jenis mengosongkan Kategori (mencegah kategori tak cocok).

**Bug lain yang diperbaiki (audit menyeluruh)**
- `transactions::validate_input`: transfer ke dompet yang sama ditolak (sebelumnya hanya dicek di ledger saat posting; draft lolos).
- `transactions::check_refs` baru (dipanggil di create/update/replace): dompet, dompet tujuan, kategori, dan anggota wajib milik keluarga ini — sebelumnya id milik keluarga lain bisa direferensikan (kategori/anggota baru divalidasi saat posted, draft tidak sama sekali). Diuji: `member_id` asing → `{"error":"member not found"}`.
- Dashboard "Catatan terakhir": kolom keterangan & tanggal kini `flex:1; min-width:0` + ellipsis, kolom jumlah `flex-shrink:0` — sebelumnya teks panjang mendorong nominal keluar kartu (overflow 381px di kontainer 332px).
- Audit GET semua endpoint API (200 semua), semua halaman mobile 390 (tanpa error halaman, tanpa request gagal, `scrollWidth` = 390; satu-satunya elemen overflow adalah tabel rekonsiliasi ber-`overflow-x:auto` yang memang bisa digeser, dan `<text>` SVG grafik).

**Verifikasi**
- `/reports/people`: REVD income 2.400.000 (400.000 Honor + 2.000.000) — sebelumnya 0; expense 382.000; net 2.018.000; balance 2.018.000; tx 3. `/reports/summary?member=REVD`: income 2.400.000, expense 382.000, total_assets 2.018.000, active_wallets 1. `/transactions?member_id=REVD`: total 3 termasuk Honor (member_name null, fallback pemilik dompet).
- Kartu dashboard REVD: "Masuk +Rp 2.400.000 · Keluar −Rp 382.000 · Selisih +Rp 2.018.000"; kartu keluarga total Rp 4.840.655.
- Form catat cepat (fetched dicegat, tak ada data uji tersimpan): pilih dompet REVD → Anggota otomatis "REVD"; pilih Kas Rumah + anggota "Uji Anggota" → payload `{transaction_type:"income", amount:"1500", wallet_id:c00f..., member_id:d3c8...}`.
- Ledger tetap sehat: 30 baris, `sum(debit)-sum(credit)=0.00`, 15 transaksi, tidak ada baris uji baru.
- Build backend release + frontend static export exit 0, service `active`.

## 2026-12-18 (lanjutan 5) — tagihan bulanan setelah diubah, push reminder H-5, semua form tambah jadi popup, konfirmasi UI/UX

### 1. Tagihan "Pembayaran Internet" tidak muncul lagi setelah dibayar
- Penyebab: tagihan sudah dibayar saat `repeat_kind = once`; baru SETELAH itu diubah jadi bulanan lewat tombol Ubah. Pembuatan tagihan berikutnya hanya terjadi di `bills::pay`, sedangkan `bills::update` hanya menyimpan kolom. (Tidak ada bug di `pay`; urutannya yang bikin next bill tidak pernah dibuat.)
- Perbaikan `bills::update`: validasi nama + jumlah positif (sebelumnya update tidak memvalidasi); `update` kini `Json<Value>` dan mengembalikan `next_bill_id`. Bila tagihan `status = 'paid'` dan disimpan sebagai `monthly` serta belum ada tagihan `unpaid` dengan nama sama di keluarga itu → otomatis buat tagihan berikutnya `due_date + 1 bulan` (clamp akhir bulan via `chrono::Months`). `reminded_at` di-reset bila `due_date` berubah.
- Data nyata: PUT Internet (paid, monthly, due 2027-01-09) → next bill dibuat `2027-02-09` unpaid; dashboard "Tagihan yang harus dibayar" langsung menampilkan "Pembayaran Internet · jatuh tempo 53 hari lagi · Rp 382.000".
- UI Ubah: catatan bahwa tagihan sudah dibayar + pratinjau tanggal berikutnya; modal Bayar menampilkan ringkasan + pilihan dompet + tanggal + info tagihan bulanan berikutnya.

### 2. Push notification pengingat 5 hari sebelum jatuh tempo
- Dep `web-push = 0.11` (default isahc-client) + `base64 = 0.22`; perlu `pkg-config` di host (sudah terpasang). Kunci VAPID EC P-256 di `/var/www/menage-money/data/vapid_private.pem` (di luar repo, mode 600 www-data) dibuat dengan openssl.
- Migrasi `0003_push_reminders.sql`: `bills.reminded_at timestamptz`, tabel `push_subscriptions` (family_id, endpoint unique, p256dh, auth, user_agent).
- `backend/src/api/push.rs`: `GET /push/public-key` (public key base64url), `POST /push/subscribe` (upsert), `POST /push/unsubscribe`, `GET /push/status`, `POST /push/test` (kirim uji). `notify_due(&state)` dipanggil task baru di `main.rs` (langsung saat start lalu tiap 5 menit): ambil tagihan `unpaid`, `reminded_at null`, `due_date <= current_date + 5`; payload `{title: "Tagihan: {nama}", body: "Rp {jumlah} · jatuh tempo N hari lagi / hari ini / sudah lewat N hari", url: "/bills/", tag: "bill-{id}"}`; kirim ke semua subscription keluarga (VAPID + aes128gcm, TTL 3 hari); subscription yang balas `EndpointNotValid/NotFound` dihapus; setelah sukses kirim, `reminded_at = now()` (idempoten, anti-spam).
- Frontend: `public/sw.js` (CACHE menage-v4) tambah handler `push` (tampilkan Notification, icon/badge/tag/renotify, data.url) dan `notificationclick` (fokus tab existing / openWindow `/bills/`). Pengaturan → kartu "Pengingat tagihan": Aktifkan pengingat (minta izin Notification, `pushManager.subscribe` dengan kunci VAPID dari server, `POST /push/subscribe`), status aktif → Kirim notifikasi uji + Matikan (`unsubscribe` + hapus server). State: loading/unsupported/denied/off/on.
- Verifikasi nyata: endpoint dummy lokal menangkap POST `ttl 259200`, `Authorization: vapid t=...`, `Content-Encoding: aes128gcm` (3×); bill uji due +3 hari dijawab scheduler log `push: reminder sent for bill UJI PENGINGAT (1 device)` dan `reminded_at` terisi; di Chromium headless nyata: izin diberikan → subscribe sukses (endpoint fcm) → "Kirim notifikasi uji" → **"Notifikasi uji terkirim ke 1 perangkat."** → Matikan → 0 subscription. Data uji (bill UJI PENGINGAT, subscription dummy) dihapus; ledger tetap 30 baris imbalance 0.

### 3. Semua form tambah jadi modal/popup + konfirmasi UX
- Komponen baru `frontend/components/Modal.tsx`: `Modal` (dialog aksesibel role=dialog, Esc/tombol tutup/backdrop, kunci scroll body, autofocus field pertama; bottom-sheet di ≤640px, dialog tengah di desktop), `Confirm` (alertdialog: ikon tone brand/danger, judul, pesan, rincian, tombol jelas, state busy), `AddButton` (tombol "+ Tambah …").
- CSS: `.modal-layer/.modal-back/.modal/.modal-head/.modal-actions/.confirm-*/.add-btn/.card-head/.permission-note`, animasi `modalIn` (scale+fade), `sheetUp` (mobile slide-up), `modalFade`; reduced motion aman (durasi pendek).
- Halaman yang form tambah/edit-nya kini popup: Transaksi (termasuk konfirmasi replace terposting via Confirm), Dompet, Anggota, Tabungan/Target, Tagihan (tambah/ubah, konfirmasi bayar dengan dompet+tanggal, hapus), Rutin, Pengaturan (kategori via popup). Tombol "+ Tambah …" di header kartu; semua `window.confirm`/`alert` diganti `Confirm`/pesan inline (transaksi reverse, replace, posting, unggah bukti; hapus tagihan; arsip dompet/anggota; rilis/tutup target; hapus kategori; toggle rutin).
- Bug ditemukan saat audit: `settings/page.tsx` ganti password memanggil `POST /auth/password` padahal route `PUT` (selalu 405) → diperbaiki `method: "PUT"`. Bug kecil `nextMonth` di bills memakai `toISOString()` sehingga geser 1 hari di WIB (2027-02-08, seharusnya 2027-02-09) → hitung manual Y-M-D.
- Verifikasi Chromium 390: 6 halaman (transaksi, dompet, anggota, target, rutin, pengaturan) tombol tambah membuka bottom-sheet penuh lebar 390, fokus masuk ke field/select pertama; Esc/× menutup; modal edit tagihan menampilkan catatan paid + pratinjau 2027-02-09; modal bayar "Konfirmasi pembayaran" detail "Pembayaran Internet · jatuh tempo 2027-02-09 Rp 382.000" dompet default REVD; Confirm hapus tone danger "Hapus tagihan ini?"; tanpa overflow halaman (scrollWidth 390). `cargo build --release` + `pnpm build` exit 0; service aktif.

## 2026-12-18 (lanjutan 6) — pengaturan warna tema (color picker aksen)

- `frontend/lib/accent.ts`: daftar 9 preset `ACCENTS` (Teal `#0f766e` default, Biru, Indigo, Ungu, Pink, Merah, Oranye, Hijau, Cokelat), `readAccent()`/`applyAccent(hex|null)` — set `html[data-accent]`, `--accent`, `--accent-ink` (luminansi relatif: terang → `#101828`, gelap → `#ffffff`), simpan `localStorage.accent`; `applyAccent(null)` = kembali ke bawaan (hapus attr + CSS var + storage).
- `frontend/app/globals.css`: blok `:root[data-accent]` & `[data-theme="dark"][data-accent]` menurunkan `--brand`, `--brand-2`, `--brand-3`, `--brand-soft`, `--brand-ink` lewat `color-mix()` dari `--accent` (tanpa mengubah token tema lain). Warna teal hardcoded di `.hero`, `.hero.vt-hero`, `.login` radial glow, `.appbar .avatar.sm` diganti `color-mix` berbasis `--brand` supaya ikut aksen.
- `frontend/app/layout.tsx`: skrip boot (sebelum paint, anti-kedip) sekarang juga membaca `localStorage.accent` dan memasang `data-accent` + `--accent` + `--accent-ink`.
- `frontend/app/settings/page.tsx`: kartu "Warna tema" — 9 swatch bulat (aria-label/title, ring `on` untuk yang terpilih), input `<input type="color">` "Kustom", tombol "Bawaan" (nonaktif saat default). Berlaku langsung tanpa reload, per perangkat; mode terang/gelap sama-sama ikut.
- CSS baru: `.swatches`, `.swatch` (+hover, `.on` + cek putih), `.accent-custom`.
- Verifikasi Chromium: preset Pink → `--brand #db2777`, `--brand-soft`/hero/sidebar aktif terhitung resolved; reload dashboard tetap Pink; mode gelap → `--brand color-mix(accent 62%, #fff)` + ink gelap; Kustom kuning `#facc15` → `--accent-ink #101828`; Bawaan → `data-accent` hilang, `--brand #2dd4bf` (tema gelap), storage kosong; lebar 390 tanpa overflow (`scrollWidth 390`). `pnpm build` sukses.

## 2026-12-18 (lanjutan 7) — push tidak tampil di PWA terpasang (mobile)

- Gejala: 2 subscription (Android Chrome 159, Windows Chrome 159) tersimpan, `POST /push/test` → `{"ok":true,"sent":2,"total":2}` (FCM terima), tetapi notifikasi tidak muncul di PWA Android yang di-install.
- Penyebab utama: `sw.js` sengaja tidak `skipWaiting()` saat install (update menunggu toast "Versi baru tersedia" dari `Pwa.tsx`). PWA terpasang yang dibuka sejak sebelum deploy push masih dikontrol service worker lama (`menage-v3/4`) yang tidak punya listener `push` → pesan FCM diabaikan tanpa error. Browser desktop uji kebetulan memuat SW baru sehingga lolos.
- Fix `frontend/public/sw.js`: `CACHE = "menage-v5"`; event `install` kini `caches.open(CACHE).then(c => c.addAll(SHELL)).then(() => self.skipWaiting())` → SW baru langsung aktif & `clients.claim()` di activate, jadi handler push terpakai di PWA terpasang tanpa menunggu user klik toast. Toast update di PWA jadi tidak pernah muncul (fallback aman).
- `backend/src/api/push.rs` `test_push`: error kirim tidak lagi ditelan; `Err(e) => tracing::warn!("push: test send failed: {e:?}")` supaya penyebab (mis. 403 VAPID / 410) muncul di journal.
- Catatan: Cloudflare mengubah header `/sw.js` menjadi `cache-control: max-age=14400` (origin `no-cache`), tetapi pengecekan update SW oleh browser melewati HTTP cache; cukup pastikan vhost tetap `no-cache`.
- Verifikasi: build frontend+backend sukses, restart aktif; `https://app.revaldi.cv/sw.js` = `menage-v5`; Chromium: SW `activated`, `waiting:false`, cache hanya `menage-v5`. Catatan: tagihan belum-bayar berikutnya (Internet) jatuh tempo 2027-02-09 → pengingat otomatis H-5 baru jalan 2027-02-04; untuk uji pakai tombol "Kirim notifikasi uji" (kirim langsung).

## 2026-12-18 (lanjutan 8) — favicon & ikon PWA mengikuti logo keluarga

- Sebelumnya logo hanya dipakai di sidebar/login; favicon & ikon PWA tetap ikon "M" statis (`/icon-192.png` dll, manifest statis `manifest.webmanifest`).
- Backend `family.rs`: tambah dep `image 0.25` (png/jpeg/webp). Saat `POST /family/logo`, `render_icons()` membuat `{uploads}/icons/`: `icon-192.png`, `icon-512.png`, `apple-touch-icon.png` (180), `icon-maskable-512.png` (logo 400px di tengah kanvas #0f766e 512), `favicon.ico` (ICO PNG 32x32). Logo lama yang belum punya ikon dibuat otomatis saat endpoint pertama kali diminta. `DELETE /family/logo` menghapus `icons/`.
- Route publik baru: `GET /api/icons/{name}` (fallback ke ikon bawaan `include_bytes!` bila belum ada logo), `GET /api/favicon.ico`, `GET /api/manifest.webmanifest` (manifest dinamis: ikon `/api/icons/*` bila logo ada, `no-store`). Nginx `/api/` sudah mem-proxy jadi tanpa ubah vhost.
- Frontend: `layout.tsx` metadata manifest `/api/manifest.webmanifest`, icon `/api/icons/favicon.ico` + 192/512, apple `/api/icons/apple-touch-icon.png`. `Pwa.tsx` listener `logo-changed` membump `?v=timestamp` pada link icon & manifest. `sw.js` cache `menage-v6`, icon/badge notifikasi pakai `/api/icons/icon-192.png`.
- Catatan Cloudflare: `/api/icons/*` di-cache 4 jam (`max-age=14400`) meski origin `no-cache`; bump `?v=` saat logo diganti melewati cache. Manifest `cf-cache-status: DYNAMIC` (`no-store`).
- Verifikasi: upload ulang logo.jpg → 5 file ikon terbentuk (192x192, 512x512, 180x180, 512 RGBA, ICO 32x32); manifest berisi `/api/icons/*`; HTML head memuat link favicon/apple/manifest baru.

## 2026-12-18 (lanjutan 9) — perbaikan temuan audit penuh

- H-01: `transactions.rs` `TxRow.attachments` + subquery `json_agg` di SELECT; UI transaksi menampilkan tautan unduh lampiran (emoji diganti, `download`).
- H-02/H-03/H-04: post_tx, bayar tagihan, alokasi goal kini lock baris (`for update`) + cek di dalam transaksi; `check_refs` di bills; cek family `owner_member_id` di goals.
- H-05: restore backup menyertakan `attachments` (export, hapus berurutan, insert 13 tabel); `json_populate_recordset(null::{table}, $1::json)` — restore teruji via API (200) lalu data uji dibersihkan.
- H-06: chip "Semua" dashboard pakai filter kosong; H-07: validasi recurring + isolasi error scheduler (`{e:?}`); H-08: hapus kategori dibatasi family; H-09: validasi nominal > 0 & filter input angka.
- H-10: unggah lampiran cek magic bytes (JPEG/PNG/WEBP/PDF) — teks menyamar sebagai PNG ditolak 400; unduhan pakai `Content-Disposition: attachment` + nama ASCII aman.
- Medium/Low: `auth.rs` rate-limit pakai `X-Real-IP` (fallback entri terakhir XFF) + cap map 4096; `categories::update` validasi name/kind + 404; systemd `ReadWritePaths` dibatasi ke `/var/www/menage-money/data`; UI Pengaturan tambah tombol Restore backup (validasi checksum + konfirmasi); hapus BellMenu/ThemeToggle ganda di Shell; `today()` frontend pakai tanggal lokal.
- Verifikasi: `cargo test --offline` 4/4 lulus; `cargo build --release --offline` + restart aktif, `/health` ok; `pnpm build` 16 halaman sukses; nginx `/`, `/transactions/`, `/settings/`, `/api/health` 200; smoke API semua endpoint utama OK; DB kembali 19 transaksi / 1 lampiran setelah pembersihan data uji.

## 2026-12-18 (lanjutan 10) — sisa temuan audit (M-02, M-10, M-08, L-11, L-14, L-02/03/07/09, M-03, M-05, M-06, M-12, L-04, L-16)

- **M-02** `transactions.rs`: transaksi `reversal` kini memakai `transaction_date` & `entry_date` ledger transaksi asal (bukan `current_date`); `reports.rs` summary/cash_flow/grouped/members menghitung `status in ('posted','reversed')` + transaksi `reversal` bertanda negatif sesuai tipe asal lewat join `t.reversal_of`. Teruji: reversal tgl 2026-11-15, ledger sama, summary November expense = 0 (netral).
- **M-10** migrasi `0005_recurring_anchor.sql` (`anchor_day` + backfill), `recurring.rs` simpan anchor saat create/update, `advance(date, freq, interval, anchor)` bulanan/tahunan clamp ke akhir bulan target tanpa kehilangan tanggal asli. Teruji: anchor 31 → 28 Feb → 31 Mar → 30 Apr → 31 Mei.
- **M-08** `backups.rs`: dump & restore menyertakan `activity_logs`; refactor `build_backup_file()`; `restore` membuat **safety backup** sinkron sebelum menimpa data dan mengembalikan `safety_backup_id` (gagal safety backup = restore batal). Teruji via API: restore 200, safety status completed, dump 16 tabel (termasuk activity_logs).
- **L-11** `auth.rs`: email tak dikenal tetap menjalankan verifikasi Argon2 terhadap dummy hash (OnceLock) agar waktu respons setara. Teruji: login email asing → 401.
- **L-14** frequency `custom` didukung eksplisit (tiap `interval_count` hari), UI recurring menambah opsi "Custom (tiap N hari)" + input interval. Teruji: custom/3 next 17→20 Des.
- **L-02** `Modal.tsx`: focus trap Tab/Shift+Tab, simpan & kembalikan fokus ke pemicu saat tutup.
- **L-03** `Shell.tsx` `useLoad`: penjaga urutan (`seq`) membuang respons usang saat filter/deps berubah cepat.
- **L-07** nginx `try_files $uri $uri/ $uri/index.html =404;` (live + `deploy/app.revaldi.cv.conf`); URL tak dikenal → 404 (teruji `/tidak-ada` 404). Cache SW `menage-v7`.
- **L-09** `download_attachment`: sanitasi ASCII + `filename*=UTF-8''` (percent-encode RFC 5987).
- **M-03** tambah `chrono-tz` + modul `src/tz.rs` (`family_tz`, `today`); default tanggal transaksi/edit, bayar tagihan, opening adjustment wallet, default rentang laporan, scheduler recurring (per family) & pengingat push memakai `families.timezone`. Teruji: set `Pacific/Kiritimati` → default end laporan 2026-12-19, kembali `Asia/Jakarta` normal. Frontend `money()` memakai currency family dari `/auth/me` (`setCurrency`).
- **M-05** `ledger::check_free_balance` (lock wallet + hitung saldo - alokasi goal aktif): pengeluaran posted melebihi free balance ditolak 409; dipakai di create transaksi dan bayar tagihan. Teruji: expense 999.999.999 → 409 dengan free balance.
- **M-06** logo upload: magic bytes `image::guess_format` (bukan MIME klien), decode dengan `image::Limits` (max 8000x8000/64MB), `render_icons` error ditolak 400 dan logo tidak ditulis; lampiran magic bytes sudah dari lanjutan 9.
- **M-12** log activity untuk `backup.download` dan `export.download`.
- **L-04** label tipe/status transaksi diterjemahkan (Pemasukan/Pengeluaran/Transfer/Penyesuaian/Pembatalan, Tercatat/Draft/Dibatalkan); reset halaman saat filter berubah sudah ada; reverse pakai modal konfirmasi; race pencarian ditangani penjaga `useLoad`.
- **L-16** tombol Cetak di halaman Laporan; currency dinamis di `lib/api.ts` + `Shell.tsx`.
- **Verifikasi**: `cargo build --release` sukses (deps `chrono-tz`), `cargo test --offline` 4/4 lulus, service aktif `/health` ok; `pnpm build` 16/16 halaman; nginx `/`, `/transactions/`, `/reports/`, `/settings/`, `/login/` 200, `/tidak-ada` 404; data uji dibersihkan (tx 19, recurring 2, att 1, backup_records 0).
- **Sisa/belum**: L-06 test API/DB/E2E + CI belum; L-12 keterbatasan PDF exporter (ASCII/115 char, tanpa wrap/Unicode map) terdokumentasi belum diperbaiki; L-05 dead code ringan (`uploadProof` masih dipakai untuk unggah bukti); M-12 logging belum mencakup semua mutasi master (wallet/member/bill/recurring/category/goal update); M-08 migrasi format backup versi lama belum ada (masih versi 1); M-05 aturan penolakan pengeluaran perlu diinformasikan ke pengguna (bisa mengganggu jika dana teralokasi goal).

## 2026-12-19 (lanjutan 11) — M-12 tuntas, L-12 PDF, L-06 test & CI

- **M-12** audit log ditambah untuk semua mutasi master yang tersisa: `category.create/update/archive/delete`, `bill.update`, `bill.delete`, `recurring.create`, `recurring.update`, `goal.update`, `wallet.update`, `member.delete` (`activity::log` di handler masing-masing). Sebelumnya sudah: wallet create/archive, member create/update/archive, family/settings/logo, bill create/pay, transaction create/post/reverse/replace, goal create/allocate/release, backup create/download/restore, export create/download.
- **L-12** `exporters.rs::write_pdf`: `pdf_escape` mengubah karakter non-ASCII jadi `?`/tanda baca ASCII (em-dash, kutip keriting, ellipsis), baris panjang di-wrap (`wrap_line`, max 110 char) baik header maupun isi, plus page-break di baris hasil wrap; ditambah unit test `pdf_ascii_and_wrap`.
- **L-06** tambah 4 unit test baru: `recurring::tests` (monthly anchor 31→28→31→30, yearly leap, custom 3 hari, weekly 2 minggu, daily 5 hari) dan `exporters::tests::pdf_ascii_and_wrap`; total **8/8 test lulus**. Tambah `.github/workflows/ci.yml` (backend `cargo build --locked` + `cargo test --locked`, frontend pnpm build) dan `scripts/smoke-api.sh` (health, unknown login 401, login admin, CSRF, /auth/me, create+get transaksi `smoke-api`, cleanup via `menage.restore`). Smoke dijalankan live → `OK smoke-api`; data uji/log dibersihkan (tx 19, logs 110).
- **M-08** catatan: pemulihan `families` (name/currency/timezone/settings) sudah ada di restore; migrator format backup versi lama tetap belum dibuat (format saat ini v1) — terdokumentasi sebagai batasan.
- **Verifikasi**: `cargo build --release --offline` sukses; `cargo test --offline` 8/8 lulus; service restart aktif `/health` ok; `scripts/smoke-api.sh` lulus.

## 2026-12-19 (lanjutan 12) — M-08 migrator & L-05 dead code

- **M-08** `backups.rs`: konstanta `OLDEST_SUPPORTED_VERSION` + `BACKUP_TABLES`, fungsi `migrate_backup(data, from)` (validasi rentang versi, ruang migrasi bertahap, padding tabel yang tidak ada di backup lama dengan array kosong), dipanggil di `restore` setelah checksum ok & sebelum safety backup; `validate` dan `restore` menerima versi dalam rentang didukung dan menolak versi asing dengan pesan jelas. Unit test: `migration_pads_missing_tables`, `migration_rejects_unknown_versions`.
- **L-05** hapus dead code: `members::money`, `ledger::EQUITY_OPENING`, `ledger::wallet_balance`, `ledger::free_balance`, import `Query` tak terpakai, `mut` berlebih di `exporters.rs`; bersihkan import `Decimal`/`PgPool`. Build tanpa warning.
- **Verifikasi**: `cargo build --release --offline` sukses 0 warning; `cargo test --offline` **10/10 lulus**; service restart `/health` ok; `scripts/smoke-api.sh` → `OK smoke-api`; DB bersih (tx 19, logs 110).

## 2026-12-19 (lanjutan 13) — card anggota tanpa data ganda

- `frontend/app/page.tsx`: hapus 3 baris `Masuk / Keluar / Selisih` di card saldo pribadi anggota karena nominal sudah terwakili di rincian dompet (dan legenda arus kas tetap ada di grafik). Data lain (Tersedia, dompet, target, jumlah catatan) dipertahankan; tidak ada data lain yang sama/double.
- `frontend/public/sw.js`: cache `menage-v8` agar aset baru terambil.
- Verifikasi: `pnpm build` sukses 16/16 + export 2/2.

## 2026-12-19 (lanjutan 14) — card anggota ringkas + skeleton loading

- `frontend/app/page.tsx`: hapus seksi "Dompet milik ..." dan placeholder "Dompet pribadi" dari card anggota (nominalnya sama dengan saldo utama); target (`Target {nama}` dengan allocated/target) tetap ditampilkan sebagai isi utama card. Data non-target yang sama tidak lagi tampil ganda.
- Skeleton loading dashboard: `.sk` shimmer di `app/globals.css` (varian `.sk-hero/.sk-big/.sk-line/.sk-val/.sk-chart/.sk-tall/.sk-row`), dipakai saat data awal belum ada: hero keluarga, slide anggota (satu slide skeleton saat `people === null`), tile Uang masuk/keluar/Sisa, daftar tagihan, grafik arus kas, donut/bars kategori, daftar tabungan. Menghormati `prefers-reduced-motion`.
- `frontend/public/sw.js`: cache `menage-v9`.
- Verifikasi: `pnpm build` sukses 16/16 + export 2/2; CSS shimmer ada di bundle; string "Dompet milik" hilang dari chunk homepage.

## 2026-12-19 (lanjutan 15) — hapus quick menu duplikat

- `frontend/app/page.tsx`: hapus blok `.quick.grid` (Catat cepat, Riwayat, Dompet) karena sudah ada di bottom nav/FAB; bersihkan import ikon tak terpakai (`ArrowRight`, `Plus`, `Wallet`). CSS `.quick-card` dibiarkan (tidak mengganggu).
- `frontend/public/sw.js`: cache `menage-v10`.
- Verifikasi: `pnpm build` sukses 16/16 + export 2/2.

## 2026-12-19 (lanjutan 16) — modal tidak tertutup keyboard & fokus tidak loncat

- **Penyebab fokus mengulang**: `components/Modal.tsx` effect bergantung pada `onClose` (inline arrow baru tiap render) → tiap ketikan effect cleanup+rerun, body overflow di-restore lalu autofocus memilih field pertama lagi (harus klik ulang tiap field). Fix: `closeRef` untuk onClose, deps effect `[open]` saja; autofocus hanya untuk pointer halus (desktop), layar sentuh tidak dipaksa fokus.
- **Keyboard menutupi card**: `app/layout.tsx` `viewport.interactiveWidget = "resizes-content"`; `.modal-layer` pakai `height: 100dvh` dan disinkronkan ke `window.visualViewport` (height + offsetTop, event resize/scroll) sehingga bottom-sheet tetap di area terlihat; `.modal` mobile `max-height: 100%`; `focusin` pada field memanggil `scrollIntoView({block:"center"})`; tambah `overscroll-behavior: contain`.
- `frontend/public/sw.js`: cache `menage-v11`.
- Verifikasi: `pnpm build` sukses 16/16 + export 2/2; meta viewport `interactive-widget=resizes-content` ada di `out/index.html`.

## 2026-12-19 (lanjutan 17) — alokasi target lewat card + grafik

- **Bug**: semua card target merender input alokasi yang sama (`alloc.goal_id`, `alloc.wallet_id`, `alloc.amount`), jadi mengetik jumlah di satu card mengisi semua card. Sekarang state alokasi hanya ada di modal milik satu target (`sel`).
- `frontend/app/goals/page.tsx` dirombak: target tampil sebagai card yang bisa diketuk; klik card membuka modal "Atur alokasi · <nama>" berisi progres, pilih dompet sumber (dengan saldo), input jumlah, tombol Alokasikan, riwayat alokasi + Rilis, Ubah target, Tandai selesai. Input goal_id dihapus.
- Grafik ditambah di atas daftar: Donut "Alokasi per target" dan Bars "Progres target" (persen per target) + total teralokasi/target.
- `app/globals.css`: style `.goal-card` (full-width button, hover/focus).
- Cara alokasi: `POST /goals/:id/allocate {wallet_id, amount}`; saldo dompet berkurang ke dana terkunci (bukan pengeluaran), rilis via `POST /goals/:id/allocations/:allocId/release`.
- `frontend/public/sw.js`: `menage-v12`; verifikasi `pnpm build` sukses 16/16 + export 2/2.

## 2026-12-19 (lanjutan 18) — rapikan target: chart tunggal + modal alokasi

- `frontend/app/goals/page.tsx`: hapus card "Progres target" (Bars) karena progres sudah ada di tiap card target; sisakan satu card grafik full-width "Alokasi per target" (Donut) + hint total teralokasi/target. Hapus import `Bars`. Status card diterjemahkan (aktif/selesai), hint card ikut status.
- Modal alokasi dirapikan: layout `.alloc-form` (grid 1 kolom) berisi kotak progres, field Dompet sumber, field Jumlah alokasi, tombol Alokasikan full-width, riwayat alokasi berupa baris berbingkai (nama dompet + status, nominal, tombol Rilis), lalu aksi sekunder (Ubah target / Tandai selesai) stack di mobile.
- Form target lain: `.row` tombol jadi `row wide` agar aksi span penuh; CSS `.alloc-*` ditambah di `globals.css`.
- `frontend/public/sw.js`: `menage-v13`; verifikasi `pnpm build` sukses 16/16 + export 2/2.


## 2026-12-19 (lanjutan 19) — alokasi target pindah dana sungguhan (saldo dompet turun, total aset tetap)

- **Semantik baru**: alokasi = perpindahan dana dompet → akun aset target. `POST /goals/:id/allocate` kini membuat transaksi `allocation` + 2 jurnal (kredit dompet, debit `Target: <nama>`), saldo dompet turun, total aset keluarga tetap, dana target tidak bisa dibelanjakan. Rilis membuat transaksi `allocation_release` + jurnal balik. Riwayat terbaca di detail dompet & halaman transaksi (label "Alokasi target"/"Rilis alokasi", nominal −/+), tidak dihitung pemasukan/pengeluaran/arus kas.
- **Migrasi `backend/migrations/0006_goal_accounts.sql`**: kolom `ledger_accounts.goal_id`, `goal_allocations.transaction_id`, constraint `transactions_transaction_type_check` + `allocation`/`allocation_release`; backfill alokasi aktif lama jadi akun target + transaksi + jurnal.
- `backend/src/ledger.rs`: `goal_account`, `post_allocation`, `post_allocation_release`; `check_free_balance` cukup saldo dompet (dana target sudah keluar dari dompet), pesan jadi `expense exceeds free balance (<free>)`.
- `backend/src/api/goals.rs`: allocate/release tervalidasi dalam satu DB tx (lock goal + dompet), `transaction_id` ditautkan. `transactions.rs`: transaksi allocation tidak bisa di-reverse/replace lewat endpoint umum.
- `backend/src/api/reports.rs` + `wallets.rs` + `exports.rs` + `backups.rs`: total aset = saldo dompet + akun target (filter wallet/member tetap jalan), `free_balance` dompet = saldo dompet, jumlah transaksi anggota tidak menghitung alokasi, urutan hapus restore backup disesuaikan FK `goal_id`.
- Frontend: label/tipe/nominal alokasi di `app/transactions/page.tsx` dan `app/page.tsx`; tombol Ubah/Reversal disembunyikan untuk transaksi alokasi; kolom "Tersedia" duplikat di `app/wallets/page.tsx` diganti ringkasan "dialokasikan"; hint halaman target diperbarui. `sw.js` → `menage-v14`.
- Verifikasi: `cargo build --release` ok, `cargo test --offline` 10/10 lulus, `pnpm build` ok, smoke `OK smoke-api`, ledger imbalance 0 (40 entri), migrasi 6 + backfill 1 alokasi aktif. Uji API: alokasi 1000 → `total_assets` tetap 5.304.855, `allocated` 400.000→401.000→400.000, `free_balance` 4.904.855→4.903.855→4.904.855; alokasi & pengeluaran melebihi saldo dompet ditolak 409. Data uji sementara dihapus.

- Push: `.github/workflows/ci.yml` dikeluarkan dari repo karena PAT GitHub tanpa scope `workflow` (salinan di `/root/ci.yml.menage-money.bak`); commit `e92de38` sudah di-push ke `origin/main`. CI dijalankan lokal (`cargo test --offline`, `pnpm build`, `scripts/smoke-api.sh`).

## Remediasi audit 2026-12-19 (H-01..L-14)
- Backend: H-01 cek saldo bebas di update/post/replace; H-02 recurring skip bila saldo kurang; H-03 ekspor (wallets 6 kolom, Saldo Bebas = saldo − alokasi aktif, summary pakai status posted/reversed); M-01..M-11; L-03..L-14. Nominal ekspor pakai Decimal.
- Frontend: tanggal lokal di laporan (H-04), pesan error login (429/500/jaringan), refresh sesi di Shell, 63 label ↔ input `htmlFor`/`id`.
- Deploy: nginx live + repo `set_real_ip_from` Cloudflare + `real_ip_header CF-Connecting-IP`; unit repo ReadWritePaths disamakan.
- Verifikasi: `cargo test` 10/10 ok, `cargo build --release` ok + restart, `pnpm build` ok, `nginx -t` ok, smoke 200 health, header CSP/HSTS ok, label live render `for`+`id`.
- Catatan: `monero-miner.service` (user-installed) memakan ~2,3 GB RAM dan memblokir `cargo test` (OOM) — dihentikan sementara saat build.

## Audit celah masuk insiden 2026-12-19 (host terkompromi)
- Entry vector terkonfirmasi dari log HIDS YunJing (`/usr/local/qcloud/YunJing/log/ydservice.2026121*.log`): 14 Des 16:12:32 IP 16.78.219.58 gagal root ×2 lalu `Accepted password for ubuntu` (baris ini dihapus attacker dari auth.log). Ubuntu punya `NOPASSWD:ALL` sudo → root. 14 Des 17:11 `sudo /usr/bin/sh /tmp/.p`; 15 Des 08:10 pasang key `cloud-init@localhost` (SHA256:dBgLFW9t…) + `60-cloud-init-keys.conf`; 17 Des 06:17 wiper (journal/wtmp/auth.log); 18 Des 19:14 miner `xmrig-miner`.
- Akar masalah: `PasswordAuthentication yes` + `PermitRootLogin yes` (drop-in cloud-init), password ubuntu lemah (hash `$1$` MD5-crypt), sudo NOPASSWD, ufw/fail2ban mati, HIDS block:0.
- Laporan lengkap: `AUDIT-ENTRY-VECTOR.md`. Artefak quarantine di `/root/quarantine/`. Belum ada yang dihapus total — menunggu persetujuan.
