"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Confirm, Modal } from "@/components/Modal";
import { api, money, today } from "@/lib/api";

type Bill = {
  id: string; name: string; amount: string; due_date: string; status: string;
  wallet_id: string | null; category_id: string | null; notes: string | null;
  repeat_kind: "once" | "monthly";
};
type Wallet = { id: string; name: string };
type Category = { id: string; name: string; kind: string };

const EMPTY = { name: "", amount: "", due_date: today(), wallet_id: "", category_id: "", notes: "", repeat_kind: "monthly" };
const nextMonth = (d: string) => {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(d);
  if (!m) return "";
  let y = Number(m[1]), mo = Number(m[2]) + 1, day = Number(m[3]);
  if (mo > 12) { mo = 1; y += 1; }
  const last = new Date(y, mo, 0).getDate();
  day = Math.min(day, last);
  return `${y}-${String(mo).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
};

export default function BillsPage() {
  const { data, err, reload } = useLoad<Bill[]>(() => api("/bills"));
  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: categories } = useLoad<Category[]>(() => api("/categories"));
  const [form, setForm] = useState({ ...EMPTY });
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");
  const [editId, setEditId] = useState<string | null>(null);
  const [editBill, setEditBill] = useState<Bill | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const [delTarget, setDelTarget] = useState<Bill | null>(null);
  const [payTarget, setPayTarget] = useState<Bill | null>(null);
  const [payForm, setPayForm] = useState({ wallet_id: "", paid_date: today() });
  const [payErr, setPayErr] = useState("");
  const [busy, setBusy] = useState(false);

  const openAdd = () => {
    setEditId(null);
    setEditBill(null);
    setFerr("");
    setMsg("");
    setForm({ ...EMPTY });
    setFormOpen(true);
  };

  const startEdit = (b: Bill) => {
    setEditId(b.id);
    setEditBill(b);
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
    setFormOpen(true);
  };

  const closeForm = () => {
    setFormOpen(false);
    setEditId(null);
    setEditBill(null);
    setFerr("");
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFerr("");
    setMsg("");
    if (!form.name.trim()) return setFerr("Nama tagihan wajib diisi.");
    if (!(Number(form.amount) > 0)) return setFerr("Jumlah harus lebih dari nol.");
    if (!form.due_date) return setFerr("Tanggal jatuh tempo wajib diisi.");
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
        const res = await api<{ next_bill_id: string | null }>(`/bills/${editId}`, { method: "PUT", json });
        setMsg(
          res?.next_bill_id
            ? `Tagihan diperbarui. Tagihan berikutnya dibuat otomatis untuk ${nextMonth(form.due_date)}.`
            : "Tagihan diperbarui."
        );
      } else {
        await api("/bills", { json });
        setMsg("Tagihan ditambahkan.");
      }
      setFormOpen(false);
      setEditId(null);
      setEditBill(null);
      setForm({ ...EMPTY, repeat_kind: form.repeat_kind });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const openPay = (b: Bill) => {
    setPayErr("");
    setMsg("");
    setPayForm({ wallet_id: b.wallet_id || wallets?.[0]?.id || "", paid_date: today() });
    setPayTarget(b);
  };

  const confirmPay = async () => {
    if (!payTarget) return;
    if (!payForm.wallet_id) return setPayErr("Pilih dompet pembayaran dulu.");
    setBusy(true);
    setPayErr("");
    try {
      const res = await api<{ next_bill_id: string | null }>(`/bills/${payTarget.id}/pay`, {
        json: { wallet_id: payForm.wallet_id, paid_date: payForm.paid_date || today() },
      });
      const next = payTarget.repeat_kind === "monthly" ? nextMonth(payTarget.due_date) : "";
      setMsg(
        res.next_bill_id
          ? `"${payTarget.name}" dibayar. Tagihan berikutnya sudah disiapkan (jatuh tempo ${next}).`
          : `"${payTarget.name}" dibayar.`
      );
      setPayTarget(null);
      reload();
    } catch (e: any) {
      setPayErr(e.message);
    } finally {
      setBusy(false);
    }
  };

  const del = (b: Bill) => setDelTarget(b);
  const doDelete = async () => {
    if (!delTarget) return;
    try {
      await api(`/bills/${delTarget.id}`, { method: "DELETE" });
      setMsg(`Tagihan "${delTarget.name}" dihapus.`);
      setDelTarget(null);
      reload();
    } catch (e: any) {
      setDelTarget(null);
      setFerr(e.message);
    }
  };

  const editingPaid = !!editBill && editBill.status === "paid";
  const nextPreview = nextMonth(form.due_date);

  return (
    <Shell title="Tagihan" subtitle="Catat tagihan berulang atau sekali bayar; pembayaran dicatat sebagai pengeluaran.">
      <div className="card">
        <div className="card-head">
          <h2>Daftar tagihan</h2>
          <AddButton label="Tambah tagihan" onClick={openAdd} />
        </div>
        {err ? <p className="err">{err}</p> : null}
        {msg ? <p className="ok" style={{ marginBottom: 8 }}>{msg}</p> : null}
        {ferr && !formOpen ? <p className="err" style={{ marginBottom: 8 }}>{ferr}</p> : null}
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
                  {b.status !== "paid" ? <button className="small" onClick={() => openPay(b)}>Bayar</button> : null}{" "}
                  <button className="ghost small" onClick={() => startEdit(b)}>Ubah</button>{" "}
                  <button className="ghost small" onClick={() => del(b)}>Hapus</button>
                </td>
              </tr>
            ))}
            {(data ?? []).length === 0 ? <tr><td colSpan={5} className="muted">Belum ada tagihan.</td></tr> : null}
          </tbody>
        </table></div>
      </div>

      <Modal
        open={formOpen}
        onClose={closeForm}
        title={editId ? "Ubah tagihan" : "Tambah tagihan"}
        subtitle={editingPaid ? "Tagihan ini sudah dibayar. Ubah menjadi bulanan untuk menyiapkan tagihan berikutnya." : undefined}
      >
        <form onSubmit={submit}>
          <div className="form">
            <div>
              <label htmlFor="nama-1">Nama</label>
              <input id="nama-1" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
            </div>
            <div>
              <label htmlFor="jumlah-2">Jumlah</label>
              <input id="jumlah-2" value={form.amount} onChange={(e) => setForm({ ...form, amount: e.target.value })} inputMode="decimal" required />
            </div>
            <div>
              <label htmlFor="jatuh-tempo-3">Jatuh tempo</label>
              <input id="jatuh-tempo-3" type="date" value={form.due_date} onChange={(e) => setForm({ ...form, due_date: e.target.value })} required />
            </div>
            <div>
              <label htmlFor="dompet-4">Dompet</label>
              <select id="dompet-4" value={form.wallet_id} onChange={(e) => setForm({ ...form, wallet_id: e.target.value })}>
                <option value="">— default —</option>
                {(wallets ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
            </div>
            <div>
              <label htmlFor="kategori-5">Kategori</label>
              <select id="kategori-5" value={form.category_id} onChange={(e) => setForm({ ...form, category_id: e.target.value })}>
                <option value="">— tanpa kategori —</option>
                {(categories ?? []).filter((c) => c.kind === "expense").map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
              </select>
            </div>
            <div>
              <label htmlFor="jenis-pembayaran-6">Jenis pembayaran</label>
              <select id="jenis-pembayaran-6" value={form.repeat_kind} onChange={(e) => setForm({ ...form, repeat_kind: e.target.value })}>
                <option value="monthly">Tiap bulan (otomatis dibuat lagi)</option>
                <option value="once">Sekali bayar</option>
              </select>
            </div>
            <div>
              <label htmlFor="catatan-7">Catatan</label>
              <input id="catatan-7" value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} />
            </div>
            {form.repeat_kind === "monthly" ? (
              <div className="wide permission-note">
                {editingPaid
                  ? `Setelah disimpan, tagihan berikutnya otomatis dibuat untuk ${nextPreview || "bulan depan"} bila belum ada tagihan belum-bayar dengan nama sama.`
                  : `Setiap kali dibayar, tagihan bulan berikutnya (${nextPreview || "bulan depan"}) dibuat otomatis. Pengingat dikirim 5 hari sebelum jatuh tempo.`}
              </div>
            ) : null}
            <div className="wide row">
              <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
              {editId ? <button type="button" className="ghost" onClick={closeForm}>Batal</button> : null}
            </div>
          </div>
          {ferr ? <p className="err">{ferr}</p> : null}
        </form>
      </Modal>

      <Modal
        open={!!payTarget}
        onClose={() => !busy && setPayTarget(null)}
        title="Konfirmasi pembayaran"
        subtitle="Pembayaran dicatat sebagai pengeluaran di ledger."
      >
        {payTarget ? (
          <div>
            <div className="confirm-detail">
              <span className="muted" style={{ fontSize: 12 }}>{payTarget.name} · jatuh tempo {payTarget.due_date}</span>
              <b>{money(payTarget.amount)}</b>
            </div>
            <div className="form" style={{ marginTop: 12 }}>
              <div>
                <label htmlFor="bayar-dari-dompet-8">Bayar dari dompet</label>
                <select id="bayar-dari-dompet-8" value={payForm.wallet_id} onChange={(e) => setPayForm({ ...payForm, wallet_id: e.target.value })}>
                  <option value="">— pilih dompet —</option>
                  {(wallets ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
                </select>
              </div>
              <div>
                <label htmlFor="tanggal-bayar-9">Tanggal bayar</label>
                <input id="tanggal-bayar-9" type="date" value={payForm.paid_date} onChange={(e) => setPayForm({ ...payForm, paid_date: e.target.value })} />
              </div>
              {payTarget.repeat_kind === "monthly" ? (
                <div className="wide permission-note">
                  Tagihan bulanan: setelah dibayar, tagihan berikutnya otomatis dibuat untuk {nextMonth(payTarget.due_date) || "bulan depan"}.
                </div>
              ) : null}
            </div>
            {payErr ? <p className="err">{payErr}</p> : null}
            <div className="modal-actions">
              <button type="button" className="ghost" disabled={busy} onClick={() => setPayTarget(null)}>Batal</button>
              <button type="button" disabled={busy} onClick={confirmPay}>{busy ? "Memproses…" : "Ya, bayar sekarang"}</button>
            </div>
          </div>
        ) : null}
      </Modal>

      <Confirm
        open={!!delTarget}
        tone="danger"
        title="Hapus tagihan ini?"
        message={delTarget ? `"${delTarget.name}" · ${money(delTarget.amount)}` : ""}
        detail={<span>Tagihan yang sudah dibayar tidak bisa dihapus. Menghapus tidak membatalkan transaksi pembayaran lama.</span>}
        confirmLabel="Ya, hapus"
        onConfirm={doDelete}
        onCancel={() => setDelTarget(null)}
      />
    </Shell>
  );
}
