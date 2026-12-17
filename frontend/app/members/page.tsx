"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api } from "@/lib/api";

type Member = {
  id: string; name: string; relationship: string | null; birth_date: string | null;
  notes: string | null; is_active: boolean;
};

export default function MembersPage() {
  const { data, err, reload } = useLoad<Member[]>(() => api("/members?include_archived=1"));
  const [form, setForm] = useState({ name: "", relationship: "", birth_date: "", notes: "" });
  const [editId, setEditId] = useState<string | null>(null);
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFerr("");
    setMsg("");
    try {
      const json = {
        name: form.name,
        relationship: form.relationship || null,
        birth_date: form.birth_date || null,
        notes: form.notes || null,
      };
      if (editId) {
        await api(`/members/${editId}`, { method: "PUT", json });
        setMsg("Anggota diperbarui.");
      } else {
        await api("/members", { json });
        setMsg("Anggota ditambahkan.");
      }
      setEditId(null);
      setForm({ name: "", relationship: "", birth_date: "", notes: "" });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const startEdit = (m: Member) => {
    setEditId(m.id);
    setFerr("");
    setMsg("");
    setForm({
      name: m.name,
      relationship: m.relationship || "",
      birth_date: m.birth_date || "",
      notes: m.notes || "",
    });
  };

  const archive = async (m: Member) => {
    if (!confirm(`Arsipkan anggota "${m.name}"?`)) return;
    try {
      await api(`/members/${m.id}/archive`, { method: "POST", json: { active: false } });
      reload();
    } catch (e: any) {
      alert(e.message);
    }
  };

  return (
    <Shell title="Anggota" subtitle="Anggota keluarga sebagai data profil — bukan akun login.">
      <div className="card">
        <h2>Anggota keluarga</h2>
        {err ? <p className="err">{err}</p> : null}
        <div className="tw"><table>
          <thead>
            <tr>
              <th>Nama</th>
              <th>Hubungan</th>
              <th>Tanggal lahir</th>
              <th>Catatan</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {(data ?? []).map((m, i) => (
              <tr key={m.id} className="stagger-item" style={{ ["--i" as any]: i, ...(m.is_active ? {} : { opacity: 0.55 }) }}>
                <td>{m.name}</td>
                <td className="muted">{m.relationship || "—"}</td>
                <td className="muted">{m.birth_date || "—"}</td>
                <td className="muted">{m.notes || "—"}</td>
                <td className="right">
                  <button className="ghost small" onClick={() => startEdit(m)}>Ubah</button>{" "}
                  {m.is_active ? <button className="ghost small" onClick={() => archive(m)}>Arsipkan</button> : <span className="tag">arsip</span>}
                </td>
              </tr>
            ))}
            {(data ?? []).length === 0 ? <tr><td colSpan={5} className="muted">Belum ada anggota.</td></tr> : null}
          </tbody>
        </table></div>
      </div>

      <form className="card" style={{ marginTop: 14 }} onSubmit={submit}>
        <h2>{editId ? "Ubah anggota" : "Tambah anggota"}</h2>
        <div className="form">
          <div>
            <label>Nama</label>
            <input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label>Hubungan</label>
            <input value={form.relationship} onChange={(e) => setForm({ ...form, relationship: e.target.value })} placeholder="Pasangan, Anak, …" />
          </div>
          <div>
            <label>Tanggal lahir</label>
            <input type="date" value={form.birth_date} onChange={(e) => setForm({ ...form, birth_date: e.target.value })} />
          </div>
          <div>
            <label>Catatan</label>
            <input value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? <button type="button" className="ghost" onClick={() => { setEditId(null); setForm({ name: "", relationship: "", birth_date: "", notes: "" }); }}>Batal</button> : null}
          </div>
        </div>
        {msg ? <p className="ok">{msg}</p> : null}
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
    </Shell>
  );
}
