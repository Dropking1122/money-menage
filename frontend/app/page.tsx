"use client";

import Link from "next/link";
import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { Bars, Donut, FlowChart, Ring, Spark, short } from "@/components/Charts";
import { Chevron, Plus, Receipt, Wallet } from "@/components/Icons";
import { api, money } from "@/lib/api";

type Overview = {
  summary: {
    start: string; end: string;
    income: string; expense: string; transfer: string; net: string;
    total_assets: string; allocated: string; free_balance: string;
    active_wallets: number; ledger_imbalance: string;
  };
  recent_transactions: { id: string; type: string; amount: string; date: string; description: string | null; wallet: string; status: string }[];
  upcoming_bills: { id: string; name: string; amount: string; due_date: string; status: string }[];
  goals: { id: string; name: string; target_amount: string; allocated: string }[];
};

type Charts = {
  cash_flow: { period: string; income: string; expense: string }[];
  expenses_by_category: { name: string; amount: string }[];
  savings: { id: string; name: string; percent: string; allocated: string; target_amount: string }[];
};

const pct = (a: string | number, t: string | number) => {
  const ta = Number(t);
  return ta > 0 ? Math.min(100, (Number(a) / ta) * 100) : 0;
};

const iso = (d: Date) => d.toISOString().slice(0, 10);
const PERIODS = [
  { id: "1m", label: "Bulan ini", range: () => { const n = new Date(); return [iso(new Date(n.getFullYear(), n.getMonth(), 1)), iso(n)] as const; } },
  { id: "3m", label: "3 bulan", range: () => { const n = new Date(); return [iso(new Date(n.getFullYear(), n.getMonth() - 2, 1)), iso(n)] as const; } },
  { id: "1y", label: "1 tahun", range: () => { const n = new Date(); return [iso(new Date(n.getFullYear(), 0, 1)), iso(n)] as const; } },
  { id: "all", label: "Semua", range: () => ["", ""] as const },
] as const;

const due = (d: string) => {
  const n = Math.ceil((new Date(d + "T00:00:00").getTime() - Date.now()) / 86400000);
  if (n < 0) return `lewat ${Math.abs(n)} hari`;
  if (n === 0) return "hari ini";
  if (n === 1) return "besok";
  return `${n} hari lagi`;
};

export default function Dashboard() {
  const [period, setPeriod] = useState<string>("1m");
  const [from, to] = (PERIODS.find((p) => p.id === period) ?? PERIODS[0]).range();

  const qs = new URLSearchParams();
  if (from) qs.set("start", from);
  if (to) qs.set("end", to);
  if (period === "3m") qs.set("interval", "week");
  else if (period === "1y") qs.set("interval", "month");
  else qs.set("interval", "month");

  const qstr = qs.toString();
  const { data, err } = useLoad<Overview>(() => api("/reports/overview?" + qstr), [qstr]);
  const { data: ch } = useLoad<Charts>(() => api("/reports/charts?" + qstr), [qstr]);

  const s = data?.summary;
  const flow = ch?.cash_flow ?? [];
  const net = Number(s?.net ?? 0);
  const ratio = Number(s?.income ?? 0) > 0 ? (Number(s?.expense ?? 0) / Number(s?.income ?? 1)) * 100 : 0;

  return (
    <Shell title="Ringkasan" subtitle={s ? `${s.start} — ${s.end}` : "Memuat…"}>
      {err ? <p className="err">{err}</p> : null}

      <div className="chips" role="tablist" aria-label="Rentang waktu">
        {PERIODS.map((p) => (
          <button key={p.id} role="tab" aria-selected={period === p.id}
            className={"chip" + (period === p.id ? " on" : "")} onClick={() => setPeriod(p.id)}>
            {p.label}
          </button>
        ))}
      </div>

      <div className="card hero hero-2">
        <div className="hero-glow" aria-hidden="true" />
        <div className="hero-top">
          <div>
            <div className="label">Total aset keluarga</div>
            <div className="value big">{money(s?.total_assets)}</div>
          </div>
          <div className="hero-ring">
            <Ring percent={ratio} size={58} label="" />
            <small>rasio keluar</small>
          </div>
        </div>
        <Spark values={flow.length > 1 ? flow.map((f) => Number(f.income) - Number(f.expense)) : [0, net]} tone="rgba(255,255,255,.9)" />
        <div className="hero-foot">
          <span className="pill-soft">Tersedia {short(Number(s?.free_balance ?? 0))}</span>
          <span className="pill-soft">Dialokasikan {short(Number(s?.allocated ?? 0))}</span>
          <span className="pill-soft">{s?.active_wallets ?? 0} dompet</span>
        </div>
      </div>

      <div className="grid c3 tight">
        <div className="card stat lift">
          <div className="label">Pemasukan</div>
          <div className="value pos">{money(s?.income)}</div>
          <Spark values={flow.map((f) => Number(f.income))} tone="var(--pos)" />
        </div>
        <div className="card stat lift">
          <div className="label">Pengeluaran</div>
          <div className="value neg">{money(s?.expense)}</div>
          <Spark values={flow.map((f) => Number(f.expense))} tone="var(--neg)" />
        </div>
        <div className="card stat lift">
          <div className="label">Selisih</div>
          <div className={"value " + (net >= 0 ? "pos" : "neg")}>{money(s?.net)}</div>
          <SmallNote text={net >= 0 ? "surplus periode ini" : "defisit periode ini"} tone={net >= 0 ? "pos" : "neg"} />
        </div>
      </div>

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Arus kas</h2>
          <div className="legend row push">
            <span className="row"><i className="dot" style={{ background: "var(--pos)" }} /> Masuk</span>
            <span className="row"><i className="dot" style={{ background: "var(--neg)" }} /> Keluar</span>
            <Link href="/reports/" className="link-arrow">Detail <Chevron /></Link>
          </div>
        </div>
        <FlowChart rows={flow} />
      </div>

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <div className="row">
            <h2>Pengeluaran</h2>
            <Link className="push link-arrow" href="/reports/">Detail <Chevron /></Link>
          </div>
          <Donut rows={ch?.expenses_by_category ?? []} />
          <div className="hr" />
          <Bars rows={ch?.expenses_by_category ?? []} max={4} />
        </div>

        <div className="card">
          <div className="row">
            <h2>Target tabungan</h2>
            <Link className="push link-arrow" href="/goals/">Kelola <Chevron /></Link>
          </div>
          <div className="list">
            {(data?.goals ?? []).map((g) => {
              const p = pct(g.allocated, g.target_amount);
              return (
                <div className="item" key={g.id}>
                  <Ring percent={p} />
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 600 }}>{g.name}</div>
                    <div className="muted" style={{ fontSize: 12 }}>{money(g.allocated)} dari {money(g.target_amount)}</div>
                    <div className="bar thin"><span style={{ width: p + "%" }} /></div>
                  </div>
                </div>
              );
            })}
            {(data?.goals ?? []).length === 0 ? <p className="empty">Belum ada target.</p> : null}
          </div>

          <div className="hr" />
          <div className="row">
            <h2>Tagihan terdekat</h2>
            <Link className="push link-arrow" href="/bills/">Kelola <Chevron /></Link>
          </div>
          <div className="list">
            {(data?.upcoming_bills ?? []).map((b) => {
              const late = new Date(b.due_date + "T00:00:00").getTime() < Date.now();
              return (
                <div className="item" key={b.id}>
                  <span className={"avatar " + (late ? "neg" : "warn")}><Receipt /></span>
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 600 }}>{b.name}</div>
                    <div className={"muted " + (late ? "neg" : "")} style={{ fontSize: 12 }}>jatuh tempo {due(b.due_date)}</div>
                  </div>
                  <div className="push" style={{ fontWeight: 650, whiteSpace: "nowrap" }}>{money(b.amount)}</div>
                </div>
              );
            })}
            {(data?.upcoming_bills ?? []).length === 0 ? <p className="empty">Tidak ada tagihan belum dibayar.</p> : null}
          </div>
        </div>
      </div>

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Transaksi terakhir</h2>
          <Link className="push link-arrow" href="/transactions/">Semua <Chevron /></Link>
        </div>
        <div className="list">
          {(data?.recent_transactions ?? []).map((t) => (
            <div className="item" key={t.id}>
              <div className={"avatar " + (t.type === "income" ? "pos" : t.type === "expense" ? "neg" : "info")}>
                {t.type === "income" ? "↓" : t.type === "expense" ? "↑" : "⇄"}
              </div>
              <div style={{ minWidth: 0 }}>
                <div style={{ fontWeight: 600, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {t.description || t.wallet}
                </div>
                <div className="muted" style={{ fontSize: 12 }}>
                  {t.date} · {t.wallet}{t.status !== "posted" ? ` · ${t.status}` : ""}
                </div>
              </div>
              <div className="push" style={{ textAlign: "right", fontWeight: 650, whiteSpace: "nowrap" }}>
                <span className={t.type === "expense" ? "neg" : t.type === "income" ? "pos" : ""}>
                  {t.type === "expense" ? "−" : t.type === "income" ? "+" : ""}{money(t.amount)}
                </span>
              </div>
            </div>
          ))}
          {(data?.recent_transactions ?? []).length === 0 ? <p className="empty">Belum ada transaksi.</p> : null}
        </div>
      </div>

      <div className="quick grid c3 tight" style={{ marginTop: 14 }}>
        <Link href="/add/" className="card quick-card"><span className="avatar brand-soft"><Plus /></span><b>Catat cepat</b><small>Pengeluaran atau pemasukan</small></Link>
        <Link href="/transactions/" className="card quick-card"><span className="avatar brand-soft"><Receipt /></span><b>Riwayat</b><small>Filter, bukti, reversal</small></Link>
        <Link href="/wallets/" className="card quick-card"><span className="avatar brand-soft"><Wallet /></span><b>Dompet</b><small>Saldo dan alokasi</small></Link>
      </div>

      {s && Number(s.ledger_imbalance) !== 0 ? (
        <p className="err">Peringatan: ledger tidak seimbang ({s.ledger_imbalance}). Buka Laporan → rekonsiliasi.</p>
      ) : null}
    </Shell>
  );
}

function SmallNote({ text, tone }: { text: string; tone: "pos" | "neg" }) {
  return <div className={"note " + tone}>{text}</div>;
}
