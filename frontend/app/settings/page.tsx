"use client";

import { useEffect, useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api } from "@/lib/api";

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

  useEffect(() => {
    if (family) setFam({ name: family.name, currency: family.currency, timezone: family.timezone });
  }, [family]);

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
      setCat({ name: "", kind: cat.kind });
      reloadCats();
    }, catEdit ? "Kategori diperbarui." : "Kategori ditambahkan.");
  };

  const editCat = (c: Category) => {
    setCatEdit(c.id);
    setCat({ name: c.name, kind: c.kind });
  };

  const delCat = (c: Category) => {
    if (!confirm(`Hapus kategori "${c.name}"?`)) return;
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
      await api("/auth/password", { method: "POST", json: { current_password: pw.current, new_password: pw.next } });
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
              <label>Nama keluarga</label>
              <input value={fam.name} onChange={(e) => setFam({ ...fam, name: e.target.value })} required />
            </div>
            <div>
              <label>Mata uang</label>
              <input value={fam.currency} onChange={(e) => setFam({ ...fam, currency: e.target.value })} required />
            </div>
            <div>
              <label>Zona waktu</label>
              <input value={fam.timezone} onChange={(e) => setFam({ ...fam, timezone: e.target.value })} required />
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

        <form className="card" onSubmit={changePw}>
          <h2>Ganti password admin</h2>
          <div className="form">
            <div className="wide">
              <label>Password saat ini</label>
              <input type="password" value={pw.current} onChange={(e) => setPw({ ...pw, current: e.target.value })} required autoComplete="current-password" />
            </div>
            <div className="wide">
              <label>Password baru (min 12 karakter)</label>
              <input type="password" value={pw.next} onChange={(e) => setPw({ ...pw, next: e.target.value })} required minLength={12} autoComplete="new-password" />
            </div>
            <div><button type="submit">Ganti</button></div>
          </div>
        </form>

        <div className="card">
          <h2>Kategori</h2>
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
          <form className="row" style={{ marginTop: 10 }} onSubmit={addCat}>
            <input value={cat.name} onChange={(e) => setCat({ ...cat, name: e.target.value })} placeholder="Nama kategori" required />
            <select value={cat.kind} onChange={(e) => setCat({ ...cat, kind: e.target.value })} style={{ maxWidth: 130 }}>
              <option value="expense">Pengeluaran</option>
              <option value="income">Pemasukan</option>
            </select>
            <button type="submit" className="small">{catEdit ? "Simpan" : "Tambah"}</button>
            {catEdit ? (
              <button type="button" className="ghost small" onClick={() => { setCatEdit(null); setCat({ name: "", kind: cat.kind }); }}>Batal</button>
            ) : null}
          </form>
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
                      <a href={`/api/backups/${b.id}/download`} target="_blank" rel="noreferrer">Unduh</a>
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
    </Shell>
  );
}
