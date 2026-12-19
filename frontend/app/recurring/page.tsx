"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Modal } from "@/components/Modal";
import { api, money, today } from "@/lib/api";

type Recurring = {
  id: string; wallet_id: string; transfer_wallet_id: string | null; category_id: string | null;
  member_id: string | null; transaction_type: string; amount: string; description: string | null;
  frequency: string; interval_count: number; next_run_date: string; is_active: boolean;
};
type Wallet = { id: string; name: string };
type Category = { id: string; name: string; kind: string };

export default function RecurringPage() {
  const { data, err, reload } = useLoad<Recurring[]>(() => api("/recurring"));
  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: categories } = useLoad<Category[]>(() => api("/categories"));
  const [form, setForm] = useState({
    transaction_type: "expense", amount: "", wallet_id: "", transfer_wallet_id: "", category_id: "",
    description: "", frequency: "monthly", interval_count: 1, next_run_date: today(),
  });
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");
  const [editId, setEditId] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFerr("");
    setMsg("");
    try {
      const payload: any = {
        transaction_type: form.transaction_type,
        amount: form.amount,
        wallet_id: form.wallet_id,
        category_id: form.category_id || null,
        description: form.description || null,
        frequency: form.frequency,
        interval_count: form.interval_count,
        next_run_date: form.next_run_date,
      };
      if (form.transaction_type === "transfer") payload.transfer_wallet_id = form.transfer_wallet_id;
      if (editId) {
        await api(`/recurring/${editId}`, { method: "PUT", json: payload });
        setMsg("Transaksi rutin diperbarui.");
        setEditId(null);
        setFormOpen(false);
        setForm({ ...form, amount: "", description: "" });
      } else {
        await api("/recurring", { json: payload });
        setMsg("Transaksi rutin dibuat.");
        setFormOpen(false);
        setForm({ ...form, amount: "", description: "" });
      }
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const openAdd = () => {
    setEditId(null);
    setFerr("");
    setMsg("");
    setForm({ ...form, amount: "", description: "" });
    setFormOpen(true);
  };

  const startEdit = (r: Recurring) => {
    setFormOpen(true);
    setEditId(r.id);
    setFerr("");
    setMsg("");
    setForm({
      transaction_type: r.transaction_type,
      amount: r.amount,
      wallet_id: r.wallet_id,
      transfer_wallet_id: r.transfer_wallet_id || "",
      category_id: r.category_id || "",
      description: r.description || "",
      frequency: r.frequency,
      interval_count: r.interval_count,
      next_run_date: r.next_run_date,
    });
  };

  const toggle = async (r: Recurring) => {
    try {
      await api(`/recurring/${r.id}`, {
        method: "PUT",
        json: {
          wallet_id: r.wallet_id,
          transfer_wallet_id: r.transfer_wallet_id,
          category_id: r.category_id,
          member_id: r.member_id,
          transaction_type: r.transaction_type,
          amount: r.amount,
          description: r.description,
          frequency: r.frequency,
          interval_count: r.interval_count,
          next_run_date: r.next_run_date,
          is_active: !r.is_active,
        },
      });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const runNow = async () => {
    setMsg("");
    setFerr("");
    try {
      const res = await api<{ created: number }>("/recurring/run", { method: "POST" });
      setMsg(`${res.created} transaksi rutin diposting.`);
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  return (
    <Shell title="Transaksi Rutin" subtitle="Pemasukan atau pengeluaran berulang; dijalankan otomatis tiap menit oleh server.">
      <div className="card">
        <div className="row" style={{ marginBottom: 8 }}>
          <h2>Daftar rutin</h2>
          <AddButton label="Tambah rutin" onClick={openAdd} />
          <button className="ghost small push" onClick={runNow}>Jalankan sekarang</button>
        </div>
        {err ? <p className="err">{err}</p> : null}
        {msg && !formOpen ? <p className="ok" style={{ marginBottom: 8 }}>{msg}</p> : null}
        {ferr && !formOpen ? <p className="err" style={{ marginBottom: 8 }}>{ferr}</p> : null}
        <div className="tw"><table>
          <thead>
            <tr>
              <th>Keterangan</th>
              <th>Jenis</th>
              <th>Jadwal</th>
              <th>Berikutnya</th>
              <th className="num">Jumlah</th>
              <th>Status</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {(data ?? []).map((r, i) => (
              <tr key={r.id} className="stagger-item" style={{ ["--i" as any]: i }}>
                <td>{r.description || "—"}</td>
                <td><span className={"tag " + r.transaction_type}>{r.transaction_type}</span></td>
                <td className="muted">{r.frequency} / {r.interval_count}</td>
                <td className="muted">{r.next_run_date}</td>
                <td className="num">{money(r.amount)}</td>
                <td>{r.is_active ? <span className="tag posted">aktif</span> : <span className="tag">nonaktif</span>}</td>
                <td className="right">
                  <button className="ghost small" onClick={() => startEdit(r)}>Ubah</button>{" "}
                  <button className="ghost small" onClick={() => toggle(r)}>{r.is_active ? "Matikan" : "Aktifkan"}</button>
                </td>
              </tr>
            ))}
            {(data ?? []).length === 0 ? <tr><td colSpan={7} className="muted">Belum ada transaksi rutin.</td></tr> : null}
          </tbody>
        </table></div>
      </div>

      <Modal open={formOpen} onClose={() => { setFormOpen(false); setEditId(null); }} title={editId ? "Ubah rutin" : "Tambah rutin"} subtitle="Dijalankan otomatis oleh server sesuai jadwal.">
      <form onSubmit={submit}>
        <div className="form">
          <div>
            <label htmlFor="jenis-1">Jenis</label>
            <select id="jenis-1" value={form.transaction_type} onChange={(e) => setForm({ ...form, transaction_type: e.target.value })}>
              <option value="expense">Pengeluaran</option>
              <option value="income">Pemasukan</option>
              <option value="transfer">Transfer</option>
            </select>
          </div>
          <div>
            <label htmlFor="jumlah-2">Jumlah</label>
            <input id="jumlah-2" value={form.amount} onChange={(e) => setForm({ ...form, amount: e.target.value })} inputMode="decimal" required />
          </div>
          <div>
            <label htmlFor="dompet-3">Dompet</label>
            <select id="dompet-3" value={form.wallet_id} onChange={(e) => setForm({ ...form, wallet_id: e.target.value })} required>
              <option value="">— pilih —</option>
              {(wallets ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
            </select>
          </div>
          {form.transaction_type === "transfer" ? (
            <div>
              <label htmlFor="dompet-tujuan-4">Dompet tujuan</label>
              <select id="dompet-tujuan-4" value={form.transfer_wallet_id} onChange={(e) => setForm({ ...form, transfer_wallet_id: e.target.value })} required>
                <option value="">— pilih —</option>
                {(wallets ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
            </div>
          ) : (
            <div>
              <label htmlFor="kategori-5">Kategori</label>
              <select id="kategori-5" value={form.category_id} onChange={(e) => setForm({ ...form, category_id: e.target.value })}>
                <option value="">— tanpa kategori —</option>
                {(categories ?? []).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
              </select>
            </div>
          )}
          <div>
            <label htmlFor="frekuensi-6">Frekuensi</label>
            <select id="frekuensi-6" value={form.frequency} onChange={(e) => setForm({ ...form, frequency: e.target.value })}>
              <option value="daily">Harian</option>
              <option value="weekly">Mingguan</option>
              <option value="monthly">Bulanan</option>
              <option value="yearly">Tahunan</option>
              <option value="custom">Custom (tiap N hari)</option>
            </select>
          </div>
          <div>
            <label htmlFor="interval-7">Interval</label>
            <input id="interval-7" type="number" min={1} value={form.interval_count} onChange={(e) => setForm({ ...form, interval_count: Math.max(1, Number(e.target.value) || 1) })} required />
          </div>
          <div>
            <label htmlFor="mulai-tanggal-8">Mulai tanggal</label>
            <input id="mulai-tanggal-8" type="date" value={form.next_run_date} onChange={(e) => setForm({ ...form, next_run_date: e.target.value })} required />
          </div>
          <div className="wide">
            <label htmlFor="keterangan-9">Keterangan</label>
            <input id="keterangan-9" value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? (
              <button type="button" className="ghost" onClick={() => { setEditId(null); setFormOpen(false); setForm({ ...form, amount: "", description: "" }); }}>Batal</button>
            ) : null}
          </div>
        </div>
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
      </Modal>
    </Shell>
  );
}
