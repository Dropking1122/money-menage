# Audit Entry Vector — Host app.revaldi.cv (2026-12-19)

Read-only audit atas host terkompromi. Kesimpulan: attacker masuk lewat **SSH password authentication sebagai user `ubuntu`** (password lemah/diketahui attacker), lalu `sudo` tanpa password → root, pasang backdoor key, hapus log, pasang miner.

## Bukti utama (sumber yang tidak dihapus attacker)

Attacker menghapus baris `Accepted ... ubuntu` dan semua baris IP mereka dari `/var/log/auth.log`, `wtmp/btmp`, journal. Log HIDS Tencent **YunJing** (`/usr/local/qcloud/YunJing/log/ydservice.20261214.log`, `...20261215.log`) masih menyimpan baris asli:

```
2026-12-14 16:12:30.960  login failed user:root ip:16.78.219.58
2026-12-14 16:12:32.971  Failed password for root from 16.78.219.58 port 43434
2026-12-14 16:12:32.971  Accepted password for ubuntu from 16.78.219.58 port 43438 ssh2
2026-12-14 16:12:32.971  login success user:ubuntu ip:16.78.219.58
2026-12-14 16:12:34.981  Received disconnect from 16.78.219.58 port 43438
```

Nama `Accepted password for ubuntu` muncul 2 detik setelah dua percobaan root gagal → bukan brute-force butuh ribuan tebakan; kredensial `ubuntu` langsung benar. HIDS mencatat `block:0` (hanya logging, tidak memblokir).

## Timeline

| Waktu (WIB) | Kejadian | Bukti |
|---|---|---|
| 14 Des 16:12:32 | IP `16.78.219.58` gagal root ×2, lalu **berhasil login password sebagai `ubuntu`**; sesi 2 detik (recon). | YunJing `ydservice.20261214.log`; `pam_unix(sshd:session): session opened for user ubuntu` di auth.log (baris Accepted sudah dihapus). `/home/ubuntu/.cache/motd.legal-displayed` mtime 16:12. |
| 14 Des 17:11:13–17 | root fail ×2 → `Accepted password for ubuntu` → `sudo /usr/bin/sh /tmp/.p` sebagai root. Payload menulis `/tmp/.ka`, `/tmp/.kb` (md5 `e94c9d6962932a164317ea3b3a3b807d`, 1535 byte), menghapus `.bash_history.tmp`. | auth.log baris sudo; YunJing `Malware:113 ... /tmp/.ka`, `/tmp/.kb`; `.sudo_as_admin_successful` mtime 17:11. |
| 15 Des 08:09:57 | Login password `ubuntu` lagi (IP sama), port 58306. | YunJing `ydservice.20261215.log`; auth.log session opened. |
| 15 Des 08:10:01–02 | Login password `ubuntu` (port 55582) → `sudo /usr/bin/sh`; dibuat `/var/lib/systemd/.keys/root.pub` (ctime 08:10:01.897, mtime dimundurkan ke 2026-12-02 12:39), `/etc/ssh/sshd_config.d/60-cloud-init-keys.conf`, reload sshd; `Accepted publickey for root ... SHA256:dBgLFW9t8H0pNdqnCwGQYZnDtE6vXRsh/4W/C872J5I` (akun key `cloud-init@localhost`). | ctime `stat` root.pub; auth.log; YunJing. |
| 15 Des 08:15 → 17 Des | Login root pakai key attacker berulang dari `16.78.219.58`, `43.156.176.18`, `43.156.93.137`, `43.156.213.207`. | auth.log `Accepted publickey for root`. |
| 17 Des 06:17 | Wiper dijalankan: `journalctl --vacuum`/hapus `/var/log/journal/*`, edit `wtmp/btmp` via `utmpdump`, `lastlog` dikosongkan, `.bash_history` dibersihkan; journal boot sekarang mulai 17 Des 06:17. | script `/usr/lib/systemd/systemd-journald-flush-check` (blok `.sc`); mtime `/home/ubuntu`, `/root/quarantine/keys` 06:17. |
| 17 Des 07:36 | `/opt/codex-monero-miner/xmrig` muncul (9.934.136 byte). | mtime. |
| 18 Des 19:14 | `useradd xmrig-miner` (UID 999), unit `monero-miner.service`, `/var/lib/monero-miner`, `YDLive/YDService` → symlink `/dev/null`. | auth.log; mtime unit. |
| 19 Des 21:14 | `xmrig` OOM-killed → RAM bebas, miner & backdoor ditemukan. | dmesg; audit ini. |

## Celah yang dipakai (root cause)

1. **SSH password auth aktif** — `/etc/ssh/sshd_config.d/50-cloud-init.conf`: `PasswordAuthentication yes`; `/etc/ssh/sshd_config.d/00-enable-root.conf`: `PermitRootLogin yes`. Efektif `sshd -T`: `permitrootlogin yes`, `passwordauthentication yes`.
2. **Password user `ubuntu` lemah / diketahui attacker** — langsung sukses setelah 2 tebakan root; hash `/etc/shadow` memakai `$1$` (MD5-crypt, cepat di-crack), di-set 2 Des 2026 saat provisioning (berbeda dari password vendor-data cloud-init; password diubah setelah provisioning).
3. **`ubuntu` punya sudo NOPASSWD ALL** — `/etc/sudoers:65` dan `/etc/sudoers.d/90-cloud-init-users` → satu kredensial ubuntu = root penuh.
4. **Tanpa firewall host / fail2ban** — ufw inactive, fail2ban inactive; port 22 terbuka publik; 9.2xx percobaan `Failed password for root` (13–19 Des) tidak pernah diblokir; HIDS YunJing `block:0`.
5. **Backdor persisten** — script `/usr/lib/systemd/systemd-journald-flush-check` + timer tiap 11 menit yang memastikan key root, drop-in sshd, dan bisa menghapus log saat `.sc` ada. File backdoor diberi timestamp mundur (mtime 2 Des, ctime 15 Des).
6. **Kredensial tidak dirotasi / remotes publik** — repo GitHub `Dropking1122/money-menage` publik (HTTP 200); PAT pernah tersimpan di URL remote pada bash_history (sudah dibersihkan attacker). Semua kredensial di host ini harus dianggap bocor.

## Status penanganan sejauh ini

- `monero-miner.service` + `systemd-journald-flush-check.timer/service`: stopped + disabled.
- `/root/.ssh/authorized_keys` dikosongkan (0 byte), `60-cloud-init-keys.conf` dihapus, `/var/lib/systemd/.keys` dipindah ke `/root/quarantine/keys`, script & conf di `/root/quarantine/`.
- `sshd -t` OK + reload; integritas `openssh-server`, `systemd` (`dpkg -V`) bersih; tidak ada authorized_keys lain; cron bersih (hanya stargate Tencent); `/etc/ld.so.preload` kosong.
- **Belum**: user `xmrig-miner`, `/opt/codex-monero-miner`, `/var/lib/monero-miner`, unit `monero-miner.service` + unit/script backdoor masih ada di disk (disabled); password auth & PermitRootLogin masih `yes`; ufw/fail2ban belum aktif; rotasi kredensial belum.

## Rekomendasi (butuh persetujuan)

1. Hapus total artefak attacker: `userdel xmrig-miner`, `rm -rf /opt/codex-monero-miner /var/lib/monero-miner`, hapus `monero-miner.service`, `systemd-journald-flush-check.{service,timer}`, `/usr/lib/systemd/systemd-journald-flush-check`, `daemon-reload`.
2. Nonaktifkan password auth: hapus/ubah `50-cloud-init.conf` + `00-enable-root.conf` → `PasswordAuthentication no`, `PermitRootLogin prohibit-password` (pastikan key user sendiri sudah terpasang lebih dulu).
3. Kunci password `ubuntu` (`passwd -l ubuntu`) atau hapus sudo NOPASSWD-nya.
4. Aktifkan `ufw` (22/80/443 saja; 4000 & 20128 tertutup) + fail2ban; review kenapa port 4000/20128 listen 0.0.0.0.
5. Rotasi semua kredensial: password root/ubuntu/DB, PAT GitHub, `.env` pay gateway & aplikasi, API key, SSH key.
6. Karena root diambil alih 14–19 Des, disarankan rebuild host dari image bersih; audit ini belum menjamin tidak ada persistence lain.
