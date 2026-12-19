"use client";

import { useEffect, useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Confirm, Modal } from "@/components/Modal";
import { api } from "@/lib/api";
import { ACCENTS, applyAccent, readAccent } from "@/lib/accent";

type Family = { id: string; name: string; currency: string; timezone: string };
type Category = { id: string; name: string; kind: string };
type Job = { id: string; kind: string; format: string; status: string; error: string | null; created_at: string };
type Backup = { id: string; status: string; checksum: string | null; error: string | null; created_at: string };
type Activity = { id: string; action: string; entity_type: string | null; created_at: string; user: string | null };

export default function SettingsPage() {
  const { data: family, reload: reloadFamily } = useLoad<Family>(() => api("/family"));
  const { data: cats, reload: reloadCats } = useLoad<Category[]>(() => api("/categories"));
  const { data: exports, reload: reloadExports } = useLoad<Job[]>(() => api("/exports"));
  const { data: backups, reload: reloadBackups } = useLoad<Backup[]>(() => api("/backups"));
  const { data: activity } = useLoad<Activity[]>(() => api("/activity?limit=50"));

  const [fam, setFam] = useState({ name: "", currency: "", timezone: "" });
  const [cat, setCat] = useState({ name: "", kind: "expense" });
  const [catEdit, setCatEdit] = useState<string | null>(null);
  const [exp, setExp] = useState({ kind: "transactions", format: "xlsx" });
  const [pw, setPw] = useState({ current: "", next: "" });
  const [msg, setMsg] = useState("");
  const [err, setErr] = useState("");
  const [logoVer, setLogoVer] = useState(0);
  const [catOpen, setCatOpen] = useState(false);
  const [catDel, setCatDel] = useState<Category | null>(null);
  const [pushState, setPushState] = useState<"loading" | "unsupported" | "off" | "denied" | "on">("loading");
  const [pushBusy, setPushBusy] = useState(false);
  const [pushMsg, setPushMsg] = useState("");
  const [accent, setAccent] = useState<string | null>(null);

  useEffect(() => {
    if (family) setFam({ name: family.name, currency: family.currency, timezone: family.timezone });
  }, [family]);

  useEffect(() => {
    setAccent(readAccent());
  }, []);

  const pickAccent = (hex: string | null) => {
    setAccent(hex);
    applyAccent(hex);
  };

  useEffect(() => {
    (async () => {
      if (typeof window === "undefined" || !("serviceWorker" in navigator) || !("PushManager" in window) || !("Notification" in window)) {
        setPushState("unsupported");
        return;
      }
      try {
        const reg = await navigator.serviceWorker.ready;
        const sub = await reg.pushManager.getSubscription();
        if (sub) setPushState("on");
        else setPushState(Notification.permission === "denied" ? "denied" : "off");
      } catch {
        setPushState("off");
      }
    })();
  }, []);

  const b64 = (s: string) => {
    const pad = "=".repeat((4 - (s.length % 4)) % 4);
    const raw = atob((s + pad).replace(/-/g, "+").replace(/_/g, "/"));
    return Uint8Array.from([...raw].map((c) => c.charCodeAt(0)));
  };

  const enablePush = async () => {
    setPushBusy(true);
    setPushMsg("");
    try {
      const perm = await Notification.requestPermission();
      if (perm !== "granted") {
        setPushState(perm === "denied" ? "denied" : "off");
        setPushMsg("Izin notifikasi ditolak browser.");
        return;
      }
      const { public_key } = await api<{ public_key: string }>("/push/public-key");
      const reg = await navigator.serviceWorker.ready;
      let sub = await reg.pushManager.getSubscription();
      if (!sub) {
        sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: b64(public_key) });
      }
      const j: any = sub.toJSON();
      await api("/push/subscribe", {
        json: { endpoint: j.endpoint, keys: j.keys, user_agent: navigator.userAgent },
      });
      setPushState("on");
      setPushMsg("Pengingat aktif di perangkat ini. Notifikasi dikirim 5 hari sebelum jatuh tempo.");
    } catch (e: any) {
      setPushMsg("Gagal mengaktifkan: " + e.message);
    } finally {
      setPushBusy(false);
    }
  };

  const disablePush = async () => {
    setPushBusy(true);
    setPushMsg("");
    try {
      const reg = await navigator.serviceWorker.ready;
      const sub = await reg.pushManager.getSubscription();
      if (sub) {
        await api("/push/unsubscribe", { json: { endpoint: sub.endpoint } }).catch(() => null);
        await sub.unsubscribe();
      }
      setPushState("off");
      setPushMsg("Pengingat dimatikan di perangkat ini.");
    } catch (e: any) {
      setPushMsg("Gagal mematikan: " + e.message);
    } finally {
      setPushBusy(false);
    }
  };

  const sendTestPush = async () => {
    setPushBusy(true);
    setPushMsg("");
    try {
      const r = await api<{ sent: number; total: number }>("/push/test", { method: "POST" });
      setPushMsg(`Notifikasi uji terkirim${r.sent ? ` ke ${r.sent} perangkat.` : " (server push tidak merespons; cek izin browser)."}`);
    } catch (e: any) {
      setPushMsg(e.message);
    } finally {
      setPushBusy(false);
    }
  };

  const run = async (fn: () => Promise<any>, ok: string) => {
    setErr("");
    setMsg("");
    try {
      await fn();
      setMsg(ok);
    } catch (e: any) {
      setErr(e.message);
    }
  };

  const saveFamily = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      await api("/family", { method: "PUT", json: fam });
      reloadFamily();
    }, "Pengaturan keluarga disimpan.");
  };

  const addCat = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      if (catEdit) {
        await api(`/categories/${catEdit}`, { method: "PUT", json: cat });
      } else {
        await api("/categories", { json: cat });
      }
      setCatEdit(null);
      setCatOpen(false);
      setCat({ name: "", kind: cat.kind });
      reloadCats();
    }, catEdit ? "Kategori diperbarui." : "Kategori ditambahkan.");
  };

  const openCatAdd = () => {
    setCatEdit(null);
    setCat({ name: "", kind: cat.kind });
    setCatOpen(true);
  };

  const editCat = (c: Category) => {
    setCatEdit(c.id);
    setCat({ name: c.name, kind: c.kind });
    setCatOpen(true);
  };

  const delCat = (c: Category) => setCatDel(c);
  const doDelCat = () => {
    if (!catDel) return;
    const c = catDel;
    setCatDel(null);
    run(async () => {
      await api(`/categories/${c.id}`, { method: "DELETE" });
      reloadCats();
    }, "Kategori dihapus.");
  };

  const makeExport = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      await api("/exports", { json: { kind: exp.kind, format: exp.format, filters: {} } });
      reloadExports();
    }, "Export dibuat.");
  };

  const makeBackup = () => {
    run(async () => {
      await api("/backups", { method: "POST" });
      reloadBackups();
    }, "Backup dibuat.");
  };

  const restoreBackup = (b: Backup) => {
    run(async () => {
      const v: any = await api(`/backups/${b.id}/validate`, { method: "POST", json: {} });
      if (!v?.checksum) throw new Error("Backup tidak bisa divalidasi.");
      if (!window.confirm("Restore backup ini? Semua data saat ini akan DIGANTI dengan isi backup. Lanjutkan?")) return;
      await api(`/backups/${b.id}/restore`, { method: "POST", json: { confirm: true, checksum: v.checksum } });
      setTimeout(() => window.location.reload(), 800);
    }, "Backup dipulihkan. Memuat ulang...");
  };

  const uploadLogo = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const fd = new FormData();
    fd.append("file", file);
    await run(async () => {
      await api("/family/logo", { method: "POST", body: fd });
      setLogoVer(Date.now());
      window.dispatchEvent(new Event("logo-changed"));
    }, "Logo diganti.");
    e.target.value = "";
  };

  const resetLogo = () => {
    run(async () => {
      await api("/family/logo", { method: "DELETE" });
      setLogoVer(Date.now());
      window.dispatchEvent(new Event("logo-changed"));
    }, "Logo dikembalikan ke huruf awal.");
  };

  const changePw = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      await api("/auth/password", { method: "PUT", json: { current_password: pw.current, new_password: pw.next } });
      setPw({ current: "", next: "" });
    }, "Password diganti.");
  };

  return (
    <Shell title="Pengaturan" subtitle="Keluarga, kategori, export, backup, keamanan, dan aktivitas.">
      {msg ? <p className="ok">{msg}</p> : null}
      {err ? <p className="err">{err}</p> : null}

      <div className="grid c2 settings-grid">
        <form className="card" onSubmit={saveFamily}>
          <h2>Keluarga</h2>
          <div className="form">
            <div className="wide">
              <label htmlFor="nama-keluarga-1">Nama keluarga</label>
              <input id="nama-keluarga-1" value={fam.name} onChange={(e) => setFam({ ...fam, name: e.target.value })} required />
            </div>
            <div>
              <label htmlFor="mata-uang-2">Mata uang</label>
              <input id="mata-uang-2" value={fam.currency} onChange={(e) => setFam({ ...fam, currency: e.target.value })} required />
            </div>
            <div>
              <label htmlFor="zona-waktu-3">Zona waktu</label>
              <input id="zona-waktu-3" value={fam.timezone} onChange={(e) => setFam({ ...fam, timezone: e.target.value })} required />
            </div>
            <div><button type="submit">Simpan</button></div>
          </div>
        </form>

        <div className="card">
          <h2>Logo aplikasi</h2>
          <p className="muted" style={{ fontSize: 13, marginTop: 0 }}>
            Tampil di sidebar, halaman masuk, dan halaman Lainnya. PNG, JPG, atau WEBP, maksimal 2MB.
          </p>
          <div className="logo-pick">
            <span className="brand-mark lg">
              <img src={"/api/logo?v=" + logoVer} alt="" onError={(e) => (e.currentTarget.style.visibility = "hidden")} />
            </span>
            <label className="btn small">
              Pilih gambar
              <input type="file" accept="image/png,image/jpeg,image/webp" onChange={uploadLogo} hidden />
            </label>
            <button type="button" className="ghost small" onClick={resetLogo}>Hapus logo</button>
          </div>
        </div>

        <div className="card">
          <h2>Warna tema</h2>
          <p className="muted" style={{ fontSize: 13, marginTop: 0 }}>
            Warna aksen untuk tombol, menu aktif, grafik, dan kartu utama. Berlaku di mode terang maupun gelap untuk perangkat ini.
          </p>
          <div className="swatches">
            {ACCENTS.map((a) => (
              <button
                key={a.hex}
                type="button"
                className={"swatch" + (accent && accent.toLowerCase() === a.hex ? " on" : "")}
                style={{ background: a.hex }}
                title={a.name}
                aria-label={"Warna " + a.name}
                onClick={() => pickAccent(a.hex)}
              />
            ))}
            <label className="accent-custom">
              <input type="color" value={accent || "#0f766e"} onChange={(e) => pickAccent(e.target.value)} aria-label="Warna khusus" />
              Kustom
            </label>
            <button type="button" className="ghost small" onClick={() => pickAccent(null)} disabled={!accent}>Bawaan</button>
          </div>
        </div>

        <div className="card">
          <h2>Pengingat tagihan</h2>
          <p className="muted" style={{ fontSize: 13, marginTop: 0 }}>
            Notifikasi push dikirim 5 hari sebelum tagihan jatuh tempo, langsung ke perangkat ini walau app sedang tidak dibuka.
          </p>
          <div className="row" style={{ flexWrap: "wrap" }}>
            {pushState === "on" ? (
              <>
                <span className="tag posted">aktif</span>
                <button type="button" className="ghost small" disabled={pushBusy} onClick={sendTestPush}>Kirim notifikasi uji</button>
                <button type="button" className="ghost small" disabled={pushBusy} onClick={disablePush}>Matikan</button>
              </>
            ) : pushState === "unsupported" ? (
              <span className="muted" style={{ fontSize: 13 }}>Browser ini tidak mendukung notifikasi push.</span>
            ) : pushState === "denied" ? (
              <span className="muted" style={{ fontSize: 13 }}>
                Izin notifikasi diblokir. Aktifkan lewat pengaturan situs di browser, lalu muat ulang halaman ini.
              </span>
            ) : (
              <button type="button" className="small" disabled={pushBusy || pushState === "loading"} onClick={enablePush}>
                {pushBusy ? "Menyiapkan…" : "Aktifkan pengingat"}
              </button>
            )}
          </div>
          {pushMsg ? <p className="permission-note">{pushMsg}</p> : null}
        </div>

        <form className="card" onSubmit={changePw}>
          <h2>Ganti password admin</h2>
          <div className="form">
            <div className="wide">
              <label htmlFor="password-saat-ini-4">Password saat ini</label>
              <input id="password-saat-ini-4" type="password" value={pw.current} onChange={(e) => setPw({ ...pw, current: e.target.value })} required autoComplete="current-password" />
            </div>
            <div className="wide">
              <label htmlFor="password-baru-min-12-kar-5">Password baru (min 12 karakter)</label>
              <input id="password-baru-min-12-kar-5" type="password" value={pw.next} onChange={(e) => setPw({ ...pw, next: e.target.value })} required minLength={12} autoComplete="new-password" />
            </div>
            <div><button type="submit">Ganti</button></div>
          </div>
        </form>

        <div className="card">
          <div className="card-head">
            <h2>Kategori</h2>
            <AddButton label="Tambah kategori" onClick={openCatAdd} />
          </div>
          <div className="tw mid"><table>
            <tbody>
              {(cats ?? []).map((c) => (
                <tr key={c.id}>
                  <td>{c.name}</td>
                  <td><span className={"tag " + c.kind}>{c.kind}</span></td>
                  <td className="right">
                    <button className="ghost small" onClick={() => editCat(c)}>Ubah</button>{" "}
                    <button className="ghost small" onClick={() => delCat(c)}>Hapus</button>
                  </td>
                </tr>
              ))}
              {(cats ?? []).length === 0 ? <tr><td className="muted">Belum ada kategori.</td></tr> : null}
            </tbody>
          </table></div>
        </div>

        <div className="card">
          <h2>Export data</h2>
          <form className="row" onSubmit={makeExport}>
            <select value={exp.kind} onChange={(e) => setExp({ ...exp, kind: e.target.value })}>
              <option value="transactions">Transaksi</option>
              <option value="summary">Ringkasan</option>
              <option value="wallets">Dompet</option>
              <option value="goals">Target</option>
              <option value="bills">Tagihan</option>
              <option value="members">Anggota</option>
            </select>
            <select value={exp.format} onChange={(e) => setExp({ ...exp, format: e.target.value })} style={{ maxWidth: 100 }}>
              <option value="xlsx">XLSX</option>
              <option value="csv">CSV</option>
              <option value="pdf">PDF</option>
            </select>
            <button type="submit" className="small">Buat</button>
          </form>
          <div className="tw"><table style={{ marginTop: 10 }}>
            <tbody>
              {(exports ?? []).map((j) => (
                <tr key={j.id}>
                  <td>{j.kind} · {j.format}</td>
                  <td><span className={"tag " + (j.status === "completed" ? "posted" : j.status === "failed" ? "expense" : "")}>{j.status}</span></td>
                  <td className="right">
                    {j.status === "completed" ? (
                      <a href={`/api/exports/${j.id}/download`} target="_blank" rel="noreferrer">Unduh</a>
                    ) : null}
                  </td>
                </tr>
              ))}
              {(exports ?? []).length === 0 ? <tr><td className="muted">Belum ada export.</td></tr> : null}
            </tbody>
          </table></div>
        </div>

        <div className="card">
          <div className="row">
            <h2>Backup</h2>
            <button className="small push" onClick={makeBackup}>Buat backup</button>
          </div>
          <p className="muted" style={{ fontSize: 13 }}>
            Backup memuat data keluarga, bukan password, token, atau secret.
          </p>
          <div className="tw"><table>
            <tbody>
              {(backups ?? []).map((b) => (
                <tr key={b.id}>
                  <td className="muted">{new Date(b.created_at).toLocaleString("id-ID")}</td>
                  <td><span className={"tag " + (b.status === "completed" ? "posted" : b.status === "failed" ? "expense" : "")}>{b.status}</span></td>
                  <td className="right">
                    {b.status === "completed" ? (
                      <span className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
                        <a href={`/api/backups/${b.id}/download`} target="_blank" rel="noreferrer">Unduh</a>
                        <button className="ghost small" onClick={() => restoreBackup(b)}>Restore</button>
                      </span>
                    ) : null}
                  </td>
                </tr>
              ))}
              {(backups ?? []).length === 0 ? <tr><td className="muted">Belum ada backup.</td></tr> : null}
            </tbody>
          </table></div>
        </div>

        <div className="card span-all">
          <h2>Aktivitas terakhir</h2>
          <div className="tw tall"><table>
            <tbody>
              {(activity ?? []).map((a) => (
                <tr key={a.id}>
                  <td className="muted">{new Date(a.created_at).toLocaleString("id-ID")}</td>
                  <td>{a.action}</td>
                  <td className="muted">{a.user || "—"}</td>
                </tr>
              ))}
              {(activity ?? []).length === 0 ? <tr><td className="muted">Belum ada aktivitas.</td></tr> : null}
            </tbody>
          </table></div>
        </div>
      </div>

      <Modal
        open={catOpen}
        onClose={() => { setCatOpen(false); setCatEdit(null); }}
        title={catEdit ? "Ubah kategori" : "Tambah kategori"}
      >
        <form onSubmit={addCat}>
          <div className="form">
            <div>
              <label htmlFor="nama-kategori-6">Nama kategori</label>
              <input id="nama-kategori-6" value={cat.name} onChange={(e) => setCat({ ...cat, name: e.target.value })} required />
            </div>
            <div>
              <label htmlFor="jenis-7">Jenis</label>
              <select id="jenis-7" value={cat.kind} onChange={(e) => setCat({ ...cat, kind: e.target.value })}>
                <option value="expense">Pengeluaran</option>
                <option value="income">Pemasukan</option>
              </select>
            </div>
            <div className="wide row">
              <button type="submit">{catEdit ? "Simpan perubahan" : "Simpan"}</button>
              <button type="button" className="ghost" onClick={() => { setCatOpen(false); setCatEdit(null); }}>Batal</button>
            </div>
          </div>
        </form>
      </Modal>

      <Confirm
        open={!!catDel}
        tone="danger"
        title="Hapus kategori ini?"
        message={catDel ? `"${catDel.name}" akan dihapus.` : ""}
        detail={<span>Kategori yang dipakai transaksi/tagihan tidak bisa dihapus.</span>}
        confirmLabel="Ya, hapus"
        onConfirm={doDelCat}
        onCancel={() => setCatDel(null)}
      />
    </Shell>
  );
}
