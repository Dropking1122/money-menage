"use client";

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api, today } from "@/lib/api";

type Wallet = { id: string; name: string; balance: string; free_balance: string; owner_member_id: string | null };
type Member = { id: string; name: string };
type Category = { id: string; name: string; kind: string };

const QUICK = [10000, 25000, 50000, 100000, 250000, 500000];

export default function AddPage() {
  const router = useRouter();
  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: categories } = useLoad<Category[]>(() => api("/categories"));
  const { data: members } = useLoad<Member[]>(() => api("/members"));
  const [type, setType] = useState("expense");
  const [amount, setAmount] = useState("");
  const [wallet, setWallet] = useState("");
  const [dest, setDest] = useState("");
  const [category, setCategory] = useState("");
  const [member, setMember] = useState("");
  const [desc, setDesc] = useState("");
  const [date, setDate] = useState(today());
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  // Dompet pertama + anggota pemilik dompet langsung terpilih agar tidak salah catat.
  useEffect(() => {
    const first = wallets?.[0];
    if (first && !wallet) {
      setWallet(first.id);
      setMember(first.owner_member_id ?? "");
    }
  }, [wallets, wallet]);

  const cats = (categories ?? []).filter((c) => c.kind === (type === "income" ? "income" : "expense"));

  const save = async (status: "posted" | "draft") => {
    setErr("");
    const w = wallet || wallets?.[0]?.id;
    if (!w) return setErr("Pilih dompet dulu.");
    const num = Number(amount);
    if (!amount.trim() || !Number.isFinite(num) || num === 0) return setErr("Jumlah tidak boleh nol.");
    if (type !== "adjustment" && num < 0) return setErr("Jumlah harus lebih dari nol.");
    if (type === "transfer" && !dest) return setErr("Pilih dompet tujuan.");
    setBusy(true);
    try {
      const payload: any = {
        transaction_type: type,
        amount,
        wallet_id: w,
        transaction_date: date,
        description: desc || null,
        status,
      };
      if (type === "transfer") payload.transfer_wallet_id = dest;
      if (type === "adjustment" && num < 0) payload.amount = String(num);
      else {
        if (category) payload.category_id = category;
        if (member) payload.member_id = member;
      }
      const tx = await api<{ id: string }>("/transactions", { json: payload });
      router.push(status === "draft" ? "/transactions/" : `/transactions/?saved=${tx?.id ?? ""}`);
    } catch (e: any) {
      setErr(e.message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Shell title="Catat cepat" subtitle="Tiga ketukan, satu transaksi.">
      <div className="card">
        <div className="row" style={{ gap: 6, marginBottom: 14 }}>
          {[
            ["expense", "Pengeluaran"],
            ["income", "Pemasukan"],
            ["transfer", "Transfer"],
            ["adjustment", "Penyesuaian"],
          ].map(([k, l]) => (
            <button
              key={k}
              className={type === k ? "small" : "ghost small"}
              onClick={() => { setType(k); setCategory(""); }}
            >
              {l}
            </button>
          ))}
        </div>

        <label htmlFor="jumlah-1">Jumlah</label>
        <input id="jumlah-1"
          inputMode="numeric"
          autoFocus
          value={amount}
          onChange={(e) => setAmount(e.target.value.replace(type === "adjustment" ? /[^0-9.-]/g : /[^0-9.]/g, ""))}
          placeholder="0"
          style={{ fontSize: 26, fontWeight: 700, padding: "12px 14px", letterSpacing: "-.5px" }}
        />
        <div className="row" style={{ gap: 6, marginTop: 8 }}>
          {QUICK.map((q) => (
            <button key={q} className="ghost small" onClick={() => setAmount(String(Number(amount || 0) + q))}>
              +{(q / 1000).toLocaleString("id-ID")}rb
            </button>
          ))}
          <button className="ghost small push" onClick={() => setAmount("")}>Hapus</button>
        </div>

        <div className="form" style={{ marginTop: 14 }}>
          <div>
            <label htmlFor="dompet-2">Dompet</label>
            <select id="dompet-2"
              value={wallet}
              onChange={(e) => {
                setWallet(e.target.value);
                const w = (wallets ?? []).find((x) => x.id === e.target.value);
                setMember(w?.owner_member_id ?? "");
              }}
            >
              {(wallets ?? []).map((w) => (
                <option key={w.id} value={w.id}>{w.name}{w.owner_member_id ? " (pribadi)" : ""}</option>
              ))}
            </select>
          </div>
          {type === "transfer" ? (
            <div>
              <label htmlFor="tujuan-3">Tujuan</label>
              <select id="tujuan-3" value={dest} onChange={(e) => setDest(e.target.value)}>
                <option value="">— pilih —</option>
                {(wallets ?? []).filter((w) => w.id !== wallet).map((w) => (
                  <option key={w.id} value={w.id}>{w.name}</option>
                ))}
              </select>
            </div>
          ) : (
            <div>
              <label htmlFor="kategori-4">Kategori</label>
              <select id="kategori-4" value={category} onChange={(e) => setCategory(e.target.value)}>
                <option value="">— tanpa kategori —</option>
                {cats.map((c) => (
                  <option key={c.id} value={c.id}>{c.name}</option>
                ))}
              </select>
            </div>
          )}
          {type !== "transfer" ? (
            <div>
              <label htmlFor="anggota-5">Anggota</label>
              <select id="anggota-5" value={member} onChange={(e) => setMember(e.target.value)}>
                <option value="">— umum —</option>
                {(members ?? []).map((m) => (
                  <option key={m.id} value={m.id}>{m.name}</option>
                ))}
              </select>
            </div>
          ) : null}
          <div>
            <label htmlFor="tanggal-6">Tanggal</label>
            <input id="tanggal-6" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
          </div>
          <div className="wide">
            <label htmlFor="keterangan-7">Keterangan</label>
            <input id="keterangan-7" value={desc} onChange={(e) => setDesc(e.target.value)} placeholder="mis. belanja pasar" />
          </div>
        </div>

        {err ? <p className="err">{err}</p> : null}
        <div className="row" style={{ marginTop: 14 }}>
          <button className="block" disabled={busy} onClick={() => save("posted")}>
            {busy ? "Menyimpan…" : "Simpan transaksi"}
          </button>
          <button className="ghost" disabled={busy} onClick={() => save("draft")}>
            Simpan draf
          </button>
        </div>
      </div>
    </Shell>
  );
}
