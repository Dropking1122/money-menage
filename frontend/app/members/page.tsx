"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Confirm, Modal } from "@/components/Modal";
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
  const [formOpen, setFormOpen] = useState(false);
  const [arch, setArch] = useState<Member | null>(null);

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
      setFormOpen(false);
      setForm({ name: "", relationship: "", birth_date: "", notes: "" });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const openAdd = () => {
    setEditId(null);
    setFerr("");
    setMsg("");
    setForm({ name: "", relationship: "", birth_date: "", notes: "" });
    setFormOpen(true);
  };

  const startEdit = (m: Member) => {
    setFormOpen(true);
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

  const archive = (m: Member) => setArch(m);
  const doArchive = async () => {
    if (!arch) return;
    try {
      await api(`/members/${arch.id}/archive`, { method: "POST", json: { active: false } });
      setMsg(`Anggota "${arch.name}" diarsipkan.`);
      setArch(null);
      reload();
    } catch (e: any) {
      setArch(null);
      setFerr(e.message);
    }
  };

  return (
    <Shell title="Anggota" subtitle="Anggota keluarga sebagai data profil — bukan akun login.">
      <div className="card">
        <div className="card-head">
          <h2>Anggota keluarga</h2>
          <AddButton label="Tambah anggota" onClick={openAdd} />
        </div>
        {err ? <p className="err">{err}</p> : null}
        {msg ? <p className="ok" style={{ marginBottom: 8 }}>{msg}</p> : null}
        {ferr ? <p className="err" style={{ marginBottom: 8 }}>{ferr}</p> : null}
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

      <Modal open={formOpen} onClose={() => { setFormOpen(false); setEditId(null); }} title={editId ? "Ubah anggota" : "Tambah anggota"}>
      <form onSubmit={submit}>
        <div className="form">
          <div>
            <label htmlFor="nama-1">Nama</label>
            <input id="nama-1" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label htmlFor="hubungan-2">Hubungan</label>
            <input id="hubungan-2" value={form.relationship} onChange={(e) => setForm({ ...form, relationship: e.target.value })} placeholder="Pasangan, Anak, …" />
          </div>
          <div>
            <label htmlFor="tanggal-lahir-3">Tanggal lahir</label>
            <input id="tanggal-lahir-3" type="date" value={form.birth_date} onChange={(e) => setForm({ ...form, birth_date: e.target.value })} />
          </div>
          <div>
            <label htmlFor="catatan-4">Catatan</label>
            <input id="catatan-4" value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? <button type="button" className="ghost" onClick={() => { setEditId(null); setFormOpen(false); setForm({ name: "", relationship: "", birth_date: "", notes: "" }); }}>Batal</button> : null}
          </div>
        </div>
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
      </Modal>
      <Confirm
        open={!!arch}
        tone="danger"
        title="Arsipkan anggota ini?"
        message={arch ? `"${arch.name}" tidak lagi muncul di pilihan anggota.` : ""}
        detail={<span>Riwayat transaksi dan dompet tetap tersimpan.</span>}
        confirmLabel="Ya, arsipkan"
        onConfirm={doArchive}
        onCancel={() => setArch(null)}
      />
    </Shell>
  );
}
