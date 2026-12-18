"use client";

import { useEffect, useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api, money, today } from "@/lib/api";

type Wallet = { id: string; name: string; type: string; balance: string; owner_member_id: string | null };
type Category = { id: string; name: string; kind: string };
type Member = { id: string; name: string };
type Tx = {
  id: string; wallet_id: string; transfer_wallet_id: string | null; category_id: string | null;
  member_id: string | null; transaction_type: string; amount: string; transaction_date: string;
  description: string | null; status: string; wallet_name: string | null; category_name: string | null;
  member_name: string | null;
};

const EMPTY = {
  transaction_type: "expense",
  amount: "",
  wallet_id: "",
  transfer_wallet_id: "",
  category_id: "",
  member_id: "",
  transaction_date: today(),
  description: "",
};

export default function TransactionsPage() {
  const [form, setForm] = useState({ ...EMPTY });
  const [msg, setMsg] = useState("");
  const [err, setErr] = useState("");
  const [filter, setFilter] = useState({ type: "", q: "", start: "", end: "", member: "" });
  const [page, setPage] = useState(1);
  // editId = transaksi yang sedang diubah; editPosted menentukan jalur simpan (draft: PUT, posted: replace).
  const [editId, setEditId] = useState<string | null>(null);
  const [editPosted, setEditPosted] = useState(false);

  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: categories } = useLoad<Category[]>(() => api("/categories"));
  const { data: members } = useLoad<Member[]>(() => api("/members"));

  // Dipakai tautan dari kartu saldo pribadi di dashboard: /transactions/?member=<id>
  useEffect(() => {
    const m = new URLSearchParams(window.location.search).get("member");
    if (m) setFilter((f) => ({ ...f, member: m }));
  }, []);

  const qs = new URLSearchParams();
  if (filter.type) qs.set("type", filter.type);
  if (filter.member) qs.set("member_id", filter.member);
  if (filter.q) qs.set("q", filter.q);
  if (filter.start) qs.set("start", filter.start);
  if (filter.end) qs.set("end", filter.end);
  qs.set("page", String(page));
  qs.set("per_page", "25");

  const { data, err: lerr, reload } = useLoad<{ items: Tx[]; total: number }>(
    () => api("/transactions?" + qs.toString()),
    [filter.type, filter.q, filter.start, filter.end, filter.member, page]
  );

  const set = (k: string) => (e: any) => setForm({ ...form, [k]: e.target.value });

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr("");
    setMsg("");
    try {
      const payload: any = {
        transaction_type: form.transaction_type,
        amount: form.amount,
        wallet_id: form.wallet_id || wallets?.[0]?.id,
        transaction_date: form.transaction_date,
        description: form.description || null,
      };
      if (form.transaction_type === "transfer") payload.transfer_wallet_id = form.transfer_wallet_id;
      if (form.category_id) payload.category_id = form.category_id;
      if (form.member_id) payload.member_id = form.member_id;
      if (editId) {
        if (editPosted) {
          if (
            !confirm(
              "Transaksi ini sudah diposting. Menyimpan perubahan akan membatalkan transaksi lama (reversal) dan mencatat transaksi baru. Lanjutkan?"
            )
          )
            return;
          await api(`/transactions/${editId}/replace`, { method: "POST", json: payload });
          setMsg("Transaksi diperbarui: transaksi lama dibatalkan, transaksi baru dicatat.");
        } else {
          await api(`/transactions/${editId}`, { method: "PUT", json: payload });
          setMsg("Transaksi diperbarui.");
        }
      } else {
        await api("/transactions", { json: payload });
        setMsg("Transaksi tersimpan.");
      }
      setEditId(null);
      setEditPosted(false);
      setForm({ ...EMPTY, wallet_id: form.wallet_id });
      reload();
    } catch (e: any) {
      setErr(e.message);
    }
  };

  const startEdit = (t: Tx) => {
    setEditId(t.id);
    setEditPosted(t.status === "posted");
    setErr("");
    setMsg("");
    setForm({
      transaction_type: t.transaction_type,
      amount: t.amount,
      wallet_id: t.wallet_id,
      transfer_wallet_id: t.transfer_wallet_id || "",
      category_id: t.category_id || "",
      member_id: t.member_id || "",
      transaction_date: t.transaction_date,
      description: t.description || "",
    });
    window.scrollTo({ top: 0, behavior: "smooth" });
  };

  const cancelEdit = () => {
    setEditId(null);
    setEditPosted(false);
    setForm({ ...EMPTY, wallet_id: form.wallet_id });
  };

  const reverse = async (t: Tx) => {
    if (!confirm(`Batalkan transaksi "${t.description || t.transaction_type}" sebesar ${money(t.amount)}? Reversal akan dicatat di ledger.`)) return;
    try {
      await api(`/transactions/${t.id}/reverse`, { method: "POST" });
      reload();
    } catch (e: any) {
      alert(e.message);
    }
  };

  const postDraft = async (t: Tx) => {
    try {
      await api(`/transactions/${t.id}/post`, { method: "POST" });
      reload();
    } catch (e: any) {
      alert(e.message);
    }
  };

  const uploadProof = async (t: Tx, file: File) => {
    const fd = new FormData();
    fd.append("file", file);
    try {
      await api(`/transactions/${t.id}/attachments`, { method: "POST", body: fd });
      alert("Bukti terunggah: " + file.name);
    } catch (e: any) {
      alert("Gagal unggah: " + e.message);
    }
  };

  const cats = (categories ?? []).filter((c) => form.transaction_type === "income" ? c.kind === "income" : form.transaction_type === "expense" ? c.kind === "expense" : true);
  const total = data?.total ?? 0;
  const pages = Math.max(1, Math.ceil(total / 25));

  return (
    <Shell title="Transaksi" subtitle="Catat pemasukan, pengeluaran, transfer antar dompet, dan penyesuaian.">
      <form className="card" onSubmit={submit}>
        <h2>{editId ? (editPosted ? "Ubah transaksi (sudah diposting)" : "Ubah transaksi (draft)") : "Tambah transaksi"}</h2>
        {editId && editPosted ? (
          <p className="muted" style={{ marginTop: 0, fontSize: 13 }}>
            Menyimpan akan membatalkan transaksi lama lewat reversal lalu mencatat transaksi baru — jejak ledger tetap utuh.
          </p>
        ) : null}
        <div className="form">
          <div>
            <label>Jenis</label>
            <select value={form.transaction_type} onChange={(e) => setForm({ ...form, transaction_type: e.target.value, category_id: "" })}>
              <option value="expense">Pengeluaran</option>
              <option value="income">Pemasukan</option>
              <option value="transfer">Transfer</option>
              <option value="adjustment">Penyesuaian</option>
            </select>
          </div>
          <div>
            <label>Jumlah (IDR)</label>
            <input inputMode="decimal" value={form.amount} onChange={set("amount")} placeholder="15000" required />
          </div>
          <div>
            <label>Tanggal</label>
            <input type="date" value={form.transaction_date} onChange={set("transaction_date")} required />
          </div>
          <div>
            <label>Dompet</label>
            <select
              value={form.wallet_id}
              onChange={(e) => {
                const w = (wallets ?? []).find((x) => x.id === e.target.value);
                setForm({ ...form, wallet_id: e.target.value, member_id: form.member_id || w?.owner_member_id || "" });
              }}
              required
            >
              <option value="">— pilih —</option>
              {(wallets ?? []).map((w) => (
                <option key={w.id} value={w.id}>{w.name}</option>
              ))}
            </select>
          </div>
          {form.transaction_type === "transfer" ? (
            <div>
              <label>Dompet tujuan</label>
              <select value={form.transfer_wallet_id} onChange={set("transfer_wallet_id")} required>
                <option value="">— pilih —</option>
                {(wallets ?? []).map((w) => (
                  <option key={w.id} value={w.id}>{w.name}</option>
                ))}
              </select>
            </div>
          ) : (
            <div>
              <label>Kategori</label>
              <select value={form.category_id} onChange={set("category_id")}>
                <option value="">— tanpa kategori —</option>
                {cats.map((c) => (
                  <option key={c.id} value={c.id}>{c.name}</option>
                ))}
              </select>
            </div>
          )}
          <div>
            <label>Anggota</label>
            <select value={form.member_id} onChange={set("member_id")}>
              <option value="">— umum —</option>
              {(members ?? []).map((m) => (
                <option key={m.id} value={m.id}>{m.name}</option>
              ))}
            </select>
          </div>
          <div className="wide">
            <label>Keterangan</label>
            <input value={form.description} onChange={set("description")} placeholder="Belanja mingguan" />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? <button type="button" className="ghost" onClick={cancelEdit}>Batal</button> : null}
          </div>
        </div>
        {msg ? <p className="ok">{msg}</p> : null}
        {err ? <p className="err">{err}</p> : null}
      </form>

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row" style={{ marginBottom: 10 }}>
          <h2>Riwayat</h2>
          <div className="push row">
            <input style={{ width: 140 }} placeholder="Cari keterangan" value={filter.q} onChange={(e) => { setPage(1); setFilter({ ...filter, q: e.target.value }); }} />
            <select style={{ width: 120 }} value={filter.member} onChange={(e) => { setPage(1); setFilter({ ...filter, member: e.target.value }); }}>
              <option value="">Semua anggota</option>
              {(members ?? []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
            <select style={{ width: 130 }} value={filter.type} onChange={(e) => { setPage(1); setFilter({ ...filter, type: e.target.value }); }}>
              <option value="">Semua jenis</option>
              <option value="income">Pemasukan</option>
              <option value="expense">Pengeluaran</option>
              <option value="transfer">Transfer</option>
              <option value="adjustment">Penyesuaian</option>
            </select>
          </div>
        </div>
        {lerr ? <p className="err">{lerr}</p> : null}
        <div className="tw"><table>
          <thead>
            <tr>
              <th>Tanggal</th>
              <th>Jenis</th>
              <th>Keterangan</th>
              <th>Dompet</th>
              <th className="num">Jumlah</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {(data?.items ?? []).map((t, i) => (
              <tr key={t.id} className="stagger-item" style={{ ["--i" as any]: i }}>
                <td className="muted">{t.transaction_date}</td>
                <td>
                  <span className={"tag " + t.transaction_type}>{t.transaction_type}</span>
                  {t.status !== "posted" ? <span className={"tag " + t.status}> {t.status}</span> : null}
                </td>
                <td>
                  {t.description || "—"}
                  <div className="muted" style={{ fontSize: 12 }}>
                    {[t.category_name, t.member_name].filter(Boolean).join(" · ")}
                  </div>
                </td>
                <td>{t.wallet_name}</td>
                <td className={"num " + (t.transaction_type === "expense" ? "neg" : t.transaction_type === "income" ? "pos" : "")}>
                  {money(t.amount)}
                </td>
                <td className="right">
                  {t.transaction_type !== "reversal" && t.status !== "reversed" ? (
                    <button className="ghost small" onClick={() => startEdit(t)}>Ubah</button>
                  ) : null}{" "}
                  {t.status === "posted" ? (
                    t.transaction_type !== "reversal" ? (
                      <button className="ghost small" onClick={() => reverse(t)}>Reversal</button>
                    ) : null
                  ) : t.status === "draft" ? (
                    <button className="small" onClick={() => postDraft(t)}>Posting</button>
                  ) : null}
                </td>
              </tr>
            ))}
            {(data?.items ?? []).length === 0 ? (
              <tr><td colSpan={6} className="muted">Belum ada data.</td></tr>
            ) : null}
          </tbody>
        </table></div>
        <div className="row" style={{ marginTop: 12 }}>
          <span className="muted" style={{ fontSize: 13 }}>{total} transaksi</span>
          <div className="push row">
            <button className="ghost small" disabled={page <= 1} onClick={() => setPage(page - 1)}>← Sebelumnya</button>
            <span className="muted" style={{ fontSize: 13 }}>{page} / {pages}</span>
            <button className="ghost small" disabled={page >= pages} onClick={() => setPage(page + 1)}>Berikutnya →</button>
          </div>
        </div>
      </div>
    </Shell>
  );
}