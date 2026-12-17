"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api, money } from "@/lib/api";

type Wallet = {
  id: string; name: string; type: string; owner_member_id: string | null; owner_name: string | null;
  currency: string; description: string | null; is_active: boolean; balance: string; allocated: string; free_balance: string;
};
type Member = { id: string; name: string };

export default function WalletsPage() {
  const { data, err, reload } = useLoad<Wallet[]>(() => api("/wallets?include_archived=1"));
  const { data: members } = useLoad<Member[]>(() => api("/members"));
  const [form, setForm] = useState({ name: "", type: "shared", owner_member_id: "", opening_balance: "", description: "" });
  const [editId, setEditId] = useState<string | null>(null);
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr2("");
    setMsg("");
    try {
      const payload: any = {
        name: form.name,
        type: form.type,
        description: form.description || null,
        opening_balance: form.opening_balance || null,
      };
      if (form.type === "personal") payload.owner_member_id = form.owner_member_id;
      if (editId) {
        // PUT hanya menerima name / pemilik / catatan; saldo awal tidak diubah lewat edit.
        await api(`/wallets/${editId}`, {
          method: "PUT",
          json: {
            name: form.name,
            owner_member_id: form.type === "personal" ? form.owner_member_id : null,
            description: form.description || null,
          },
        });
        setMsg("Dompet diperbarui.");
      } else {
        await api("/wallets", { json: payload });
        setMsg("Dompet dibuat.");
      }
      setEditId(null);
      setForm({ name: "", type: "shared", owner_member_id: "", opening_balance: "", description: "" });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const setErr2 = (v: string) => setFerr(v);

  const startEdit = (w: Wallet) => {
    setEditId(w.id);
    setFerr("");
    setMsg("");
    setForm({
      name: w.name,
      type: w.type === "personal" ? "personal" : "shared",
      owner_member_id: w.owner_member_id || "",
      opening_balance: "",
      description: w.description || "",
    });
  };

  const archive = async (w: Wallet) => {
    if (!confirm(`Arsipkan dompet "${w.name}"? Saldo harus nol.`)) return;
    try {
      await api(`/wallets/${w.id}`, { method: "DELETE", json: { active: false } });
      reload();
    } catch (e: any) {
      alert(e.message);
    }
  };

  return (
    <Shell title="Dompet" subtitle="Kas, rekening, dan dompet digital. Saldo dihitung dari ledger.">
      <div className="card">
        <h2>Dompet</h2>
        {err ? <p className="err">{err}</p> : null}
        <div className="tw"><table>
          <thead>
            <tr>
              <th>Nama</th>
              <th>Jenis</th>
              <th>Pemilik</th>
              <th className="num">Saldo</th>
              <th className="num">Dialokasikan</th>
              <th className="num">Tersedia</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {(data ?? []).map((w, i) => (
              <tr key={w.id} className="stagger-item" style={{ ["--i" as any]: i, ...(w.is_active ? {} : { opacity: 0.55 }) }}>
                <td>
                  {w.name}
                  {w.description ? <div className="muted" style={{ fontSize: 12 }}>{w.description}</div> : null}
                </td>
                <td><span className="tag">{w.type}</span></td>
                <td className="muted">{w.owner_name || "—"}</td>
                <td className="num">{money(w.balance)}</td>
                <td className="num muted">{money(w.allocated)}</td>
                <td className="num">{money(w.free_balance)}</td>
                <td className="right">
                  <button className="ghost small" onClick={() => startEdit(w)}>Ubah</button>{" "}
                  {w.is_active ? <button className="ghost small" onClick={() => archive(w)}>Arsipkan</button> : <span className="tag">arsip</span>}
                </td>
              </tr>
            ))}
            {(data ?? []).length === 0 ? <tr><td colSpan={7} className="muted">Belum ada dompet.</td></tr> : null}
          </tbody>
        </table></div>
      </div>

      <form className="card" style={{ marginTop: 14 }} onSubmit={submit}>
        <h2>{editId ? "Ubah dompet" : "Tambah dompet"}</h2>
        <div className="form">
          <div>
            <label>Nama</label>
            <input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label>Jenis</label>
            <select value={form.type} onChange={(e) => setForm({ ...form, type: e.target.value })}>
              <option value="shared">Bersama</option>
              <option value="personal">Pribadi</option>
            </select>
          </div>
          {form.type === "personal" ? (
            <div>
              <label>Pemilik</label>
              <select value={form.owner_member_id} onChange={(e) => setForm({ ...form, owner_member_id: e.target.value })} required>
                <option value="">— pilih anggota —</option>
                {(members ?? []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
              </select>
            </div>
          ) : null}
          {editId ? null : (
            <div>
              <label>Saldo awal (opsional)</label>
              <input inputMode="decimal" value={form.opening_balance} onChange={(e) => setForm({ ...form, opening_balance: e.target.value })} placeholder="0" />
            </div>
          )}
          <div>
            <label>Catatan</label>
            <input value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? <button type="button" className="ghost" onClick={() => { setEditId(null); setForm({ name: "", type: "shared", owner_member_id: "", opening_balance: "", description: "" }); }}>Batal</button> : null}
          </div>
        </div>
        {msg ? <p className="ok">{msg}</p> : null}
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
    </Shell>
  );
}
