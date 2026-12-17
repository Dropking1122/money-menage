"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api, money, today } from "@/lib/api";

type Bill = {
  id: string; name: string; amount: string; due_date: string; status: string;
  wallet_id: string | null; category_id: string | null; notes: string | null;
  repeat_kind: "once" | "monthly";
};
type Wallet = { id: string; name: string };
type Category = { id: string; name: string; kind: string };

export default function BillsPage() {
  const { data, err, reload } = useLoad<Bill[]>(() => api("/bills"));
  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: categories } = useLoad<Category[]>(() => api("/categories"));
  const [form, setForm] = useState({ name: "", amount: "", due_date: today(), wallet_id: "", category_id: "", notes: "", repeat_kind: "monthly" });
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");
  const [editId, setEditId] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFerr("");
    setMsg("");
    try {
      const json = {
        name: form.name,
        amount: form.amount,
        due_date: form.due_date,
        wallet_id: form.wallet_id || null,
        category_id: form.category_id || null,
        notes: form.notes || null,
        repeat_kind: form.repeat_kind,
      };
      if (editId) {
        await api(`/bills/${editId}`, { method: "PUT", json });
        setMsg("Tagihan diperbarui.");
      } else {
        await api("/bills", { json });
        setMsg("Tagihan ditambahkan.");
      }
      setEditId(null);
      setForm({ name: "", amount: "", due_date: today(), wallet_id: "", category_id: "", notes: "", repeat_kind: form.repeat_kind });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const startEdit = (b: Bill) => {
    setEditId(b.id);
    setFerr("");
    setMsg("");
    setForm({
      name: b.name,
      amount: b.amount,
      due_date: b.due_date,
      wallet_id: b.wallet_id || "",
      category_id: b.category_id || "",
      notes: b.notes || "",
      repeat_kind: b.repeat_kind,
    });
  };

  const pay = async (b: Bill) => {
    const wallet = b.wallet_id || wallets?.[0]?.id;
    if (!wallet) {
      alert("Buat dompet dulu.");
      return;
    }
    if (!confirm(`Bayar "${b.name}" sebesar ${money(b.amount)} dari dompet?`)) return;
    try {
      const res = await api<{ next_bill_id: string | null }>(`/bills/${b.id}/pay`, { json: { wallet_id: wallet, paid_date: today() } });
      setMsg(res.next_bill_id ? "Dibayar. Tagihan bulan depan sudah disiapkan otomatis." : "Tagihan dibayar.");
      reload();
    } catch (e: any) {
      alert(e.message);
    }
  };

  const del = async (b: Bill) => {
    if (!confirm(`Hapus tagihan "${b.name}"?`)) return;
    try {
      await api(`/bills/${b.id}`, { method: "DELETE" });
      reload();
    } catch (e: any) {
      alert(e.message);
    }
  };

  return (
    <Shell title="Tagihan" subtitle="Catat tagihan berulang atau sekali bayar; pembayaran dicatat sebagai pengeluaran.">
      <div className="card">
        <h2>Daftar tagihan</h2>
        {err ? <p className="err">{err}</p> : null}
        <div className="tw"><table>
          <thead>
            <tr>
              <th>Nama</th>
              <th>Jatuh tempo</th>
              <th className="num">Jumlah</th>
              <th>Status</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {(data ?? []).map((b, i) => (
              <tr key={b.id} className="stagger-item" style={{ ["--i" as any]: i }}>
                <td>
                  {b.name}
                  {b.notes ? <div className="muted" style={{ fontSize: 12 }}>{b.notes}</div> : null}
                  <div className="muted" style={{ fontSize: 12 }}>
                    {b.repeat_kind === "monthly" ? "tiap bulan" : "sekali bayar"}
                  </div>
                </td>
                <td className="muted">{b.due_date}</td>
                <td className="num">{money(b.amount)}</td>
                <td><span className={"tag " + (b.status === "paid" ? "posted" : "unpaid")}>{b.status}</span></td>
                <td className="right">
                  {b.status !== "paid" ? <button className="small" onClick={() => pay(b)}>Bayar</button> : null}{" "}
                  <button className="ghost small" onClick={() => startEdit(b)}>Ubah</button>{" "}
                  <button className="ghost small" onClick={() => del(b)}>Hapus</button>
                </td>
              </tr>
            ))}
            {(data ?? []).length === 0 ? <tr><td colSpan={5} className="muted">Belum ada tagihan.</td></tr> : null}
          </tbody>
        </table></div>
      </div>

      <form className="card" style={{ marginTop: 14 }} onSubmit={submit}>
        <h2>{editId ? "Ubah tagihan" : "Tambah tagihan"}</h2>
        <div className="form">
          <div>
            <label>Nama</label>
            <input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label>Jumlah</label>
            <input value={form.amount} onChange={(e) => setForm({ ...form, amount: e.target.value })} inputMode="decimal" required />
          </div>
          <div>
            <label>Jatuh tempo</label>
            <input type="date" value={form.due_date} onChange={(e) => setForm({ ...form, due_date: e.target.value })} required />
          </div>
          <div>
            <label>Dompet</label>
            <select value={form.wallet_id} onChange={(e) => setForm({ ...form, wallet_id: e.target.value })}>
              <option value="">— default —</option>
              {(wallets ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
            </select>
          </div>
          <div>
            <label>Kategori</label>
            <select value={form.category_id} onChange={(e) => setForm({ ...form, category_id: e.target.value })}>
              <option value="">— tanpa kategori —</option>
              {(categories ?? []).filter((c) => c.kind === "expense").map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
          </div>
          <div>
            <label>Jenis pembayaran</label>
            <select value={form.repeat_kind} onChange={(e) => setForm({ ...form, repeat_kind: e.target.value })}>
              <option value="monthly">Tiap bulan (otomatis dibuat lagi)</option>
              <option value="once">Sekali bayar</option>
            </select>
          </div>
          <div>
            <label>Catatan</label>
            <input value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? (
              <button type="button" className="ghost" onClick={() => { setEditId(null); setForm({ name: "", amount: "", due_date: today(), wallet_id: "", category_id: "", notes: "", repeat_kind: form.repeat_kind }); }}>Batal</button>
            ) : null}
          </div>
        </div>
        {msg ? <p className="ok">{msg}</p> : null}
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
    </Shell>
  );
}
