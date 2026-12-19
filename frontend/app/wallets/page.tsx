"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Confirm, Modal } from "@/components/Modal";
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
  // Filter pemilik: "" = semua, "shared" = dompet bersama, atau id anggota untuk saldo pribadinya.
  const [owner, setOwner] = useState("");
  const [ferr, setFerr] = useState("");
  const [formOpen, setFormOpen] = useState(false);
  const [arch, setArch] = useState<Wallet | null>(null);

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
      setFormOpen(false);
      setForm({ name: "", type: "shared", owner_member_id: "", opening_balance: "", description: "" });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const setErr2 = (v: string) => setFerr(v);

  const openAdd = () => {
    setEditId(null);
    setFerr("");
    setMsg("");
    setForm({ name: "", type: "shared", owner_member_id: "", opening_balance: "", description: "" });
    setFormOpen(true);
  };

  const startEdit = (w: Wallet) => {
    setFormOpen(true);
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

  const archive = (w: Wallet) => setArch(w);
  const doArchive = async () => {
    if (!arch) return;
    try {
      await api(`/wallets/${arch.id}`, { method: "DELETE", json: { active: false } });
      setArch(null);
      setMsg(`Dompet "${arch.name}" diarsipkan.`);
      reload();
    } catch (e: any) {
      setArch(null);
      setFerr(e.message);
    }
  };

  const shown = (data ?? []).filter((w) =>
    owner === "" ? true : owner === "shared" ? !w.owner_member_id : w.owner_member_id === owner
  );
  const sumBalance = shown.reduce((a, w) => a + Number(w.balance), 0);
  const sumAlloc = shown.reduce((a, w) => a + Number(w.allocated), 0);
  const ownerLabel = owner === "" ? "semua dompet" : owner === "shared" ? "dompet bersama" : (members ?? []).find((m) => m.id === owner)?.name || "pribadi";

  return (
    <Shell title="Dompet" subtitle="Kas, rekening, dan dompet digital. Saldo dihitung dari ledger.">
      <div className="chips">
        <button className={"chip" + (owner === "" ? " on" : "")} onClick={() => setOwner("")}>Semua</button>
        <button className={"chip" + (owner === "shared" ? " on" : "")} onClick={() => setOwner("shared")}>Bersama</button>
        {(members ?? []).map((m) => (
          <button key={m.id} className={"chip" + (owner === m.id ? " on" : "")} onClick={() => setOwner(m.id)}>{m.name}</button>
        ))}
      </div>

      <div className="card">
        <div className="row">
          <h2>Dompet · {ownerLabel}</h2>
          <span className="push muted" style={{ fontSize: 13 }}>
            Saldo {money(sumBalance)} · dialokasikan {money(sumAlloc)}
          </span>
          <AddButton label="Tambah dompet" onClick={openAdd} />
        </div>
        {err ? <p className="err">{err}</p> : null}
        {msg ? <p className="ok" style={{ marginBottom: 8 }}>{msg}</p> : null}
        {ferr ? <p className="err" style={{ marginBottom: 8 }}>{ferr}</p> : null}
        <div className="tw"><table>
          <thead>
            <tr>
              <th>Nama</th>
              <th>Jenis</th>
              <th>Pemilik</th>
              <th className="num">Saldo</th>
              <th className="num">Dialokasikan</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {shown.map((w, i) => (
              <tr key={w.id} className="stagger-item" style={{ ["--i" as any]: i, ...(w.is_active ? {} : { opacity: 0.55 }) }}>
                <td>
                  {w.name}
                  {w.description ? <div className="muted" style={{ fontSize: 12 }}>{w.description}</div> : null}
                </td>
                <td><span className="tag">{w.type}</span></td>
                <td className="muted">{w.owner_name || "—"}</td>
                <td className="num">{money(w.balance)}</td>
                <td className="num muted">{money(w.allocated)}</td>
                <td className="right">
                  <button className="ghost small" onClick={() => startEdit(w)}>Ubah</button>{" "}
                  {w.is_active ? <button className="ghost small" onClick={() => archive(w)}>Arsipkan</button> : <span className="tag">arsip</span>}
                </td>
              </tr>
            ))}
            {shown.length === 0 ? <tr><td colSpan={7} className="muted">Tidak ada dompet untuk filter ini.</td></tr> : null}
          </tbody>
        </table></div>
      </div>

      <Modal open={formOpen} onClose={() => { setFormOpen(false); setEditId(null); }} title={editId ? "Ubah dompet" : "Tambah dompet"} subtitle={editId ? "Saldo awal tidak diubah lewat ubah." : undefined}>
      <form onSubmit={submit}>
        <div className="form">
          <div>
            <label htmlFor="nama-1">Nama</label>
            <input id="nama-1" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label htmlFor="jenis-2">Jenis</label>
            <select id="jenis-2" value={form.type} onChange={(e) => setForm({ ...form, type: e.target.value })}>
              <option value="shared">Bersama</option>
              <option value="personal">Pribadi</option>
            </select>
          </div>
          {form.type === "personal" ? (
            <div>
              <label htmlFor="pemilik-3">Pemilik</label>
              <select id="pemilik-3" value={form.owner_member_id} onChange={(e) => setForm({ ...form, owner_member_id: e.target.value })} required>
                <option value="">— pilih anggota —</option>
                {(members ?? []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
              </select>
            </div>
          ) : null}
          {editId ? null : (
            <div>
              <label htmlFor="saldo-awal-opsional-4">Saldo awal (opsional)</label>
              <input id="saldo-awal-opsional-4" inputMode="decimal" value={form.opening_balance} onChange={(e) => setForm({ ...form, opening_balance: e.target.value })} placeholder="0" />
            </div>
          )}
          <div>
            <label htmlFor="catatan-5">Catatan</label>
            <input id="catatan-5" value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? <button type="button" className="ghost" onClick={() => { setEditId(null); setFormOpen(false); setForm({ name: "", type: "shared", owner_member_id: "", opening_balance: "", description: "" }); }}>Batal</button> : null}
          </div>
        </div>
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
      </Modal>
      <Confirm
        open={!!arch}
        tone="danger"
        title="Arsipkan dompet ini?"
        message={arch ? `"${arch.name}" akan disembunyikan dari daftar aktif.` : ""}
        detail={arch ? <div className="row"><span>Saldo saat ini</span><b>{money(arch.balance)}</b></div> : null}
        confirmLabel="Ya, arsipkan"
        onConfirm={doArchive}
        onCancel={() => setArch(null)}
      />
    </Shell>
  );
}