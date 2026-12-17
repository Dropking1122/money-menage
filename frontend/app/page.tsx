"use client";

import Link from "next/link";
import { Shell, useLoad } from "@/components/Shell";
import { Donut, FlowChart, Ring } from "@/components/Charts";
import { money } from "@/lib/api";
import { api } from "@/lib/api";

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
};

const pct = (a: string | number, t: string | number) => {
  const ta = Number(t);
  return ta > 0 ? Math.min(100, (Number(a) / ta) * 100) : 0;
};

export default function Dashboard() {
  const { data, err } = useLoad<Overview>(() => api("/reports/overview"));
  const { data: ch } = useLoad<Charts>(() => api("/reports/charts"));

  const s = data?.summary;
  const due = (d: string) => {
    const days = Math.ceil((new Date(d).getTime() - Date.now()) / 86400000);
    if (days < 0) return `${Math.abs(days)} hari lewat`;
    if (days === 0) return "hari ini";
    return `${days} hari lagi`;
  };

  return (
    <Shell title="Ringkasan" subtitle={s ? `${s.start} — ${s.end}` : "Memuat…"}>
      {err ? <p className="err">{err}</p> : null}

      <div className="card hero" style={{ marginBottom: 14 }}>
        <div className="label">Total aset keluarga</div>
        <div className="value" style={{ fontSize: 27 }}>{money(s?.total_assets)}</div>
        <div className="sub">
          Tersedia {money(s?.free_balance)} · Dialokasikan {money(s?.allocated)} · {s?.active_wallets ?? 0} dompet aktif
        </div>
      </div>

      <div className="grid c3">
        <div className="card stat">
          <div className="label">Pemasukan</div>
          <div className="value pos">{money(s?.income)}</div>
        </div>
        <div className="card stat">
          <div className="label">Pengeluaran</div>
          <div className="value neg">{money(s?.expense)}</div>
        </div>
        <div className="card stat">
          <div className="label">Selisih</div>
          <div className={"value " + (Number(s?.net ?? 0) >= 0 ? "pos" : "neg")}>{money(s?.net)}</div>
        </div>
      </div>

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <div className="row">
            <h2>Arus kas</h2>
            <Link className="push" href="/reports/">Detail →</Link>
          </div>
          <div className="legend row" style={{ gap: 14, marginBottom: 6, fontSize: 12 }}>
            <span className="row" style={{ gap: 5 }}>
              <i className="dot" style={{ background: "#0f766e" }} /> Masuk
            </span>
            <span className="row" style={{ gap: 5 }}>
              <i className="dot" style={{ background: "#ef4444" }} /> Keluar
            </span>
          </div>
          <FlowChart rows={ch?.cash_flow ?? []} />
        </div>

        <div className="card">
          <div className="row">
            <h2>Pengeluaran</h2>
            <Link className="push" href="/reports/">Detail →</Link>
          </div>
          <Donut rows={ch?.expenses_by_category ?? []} />
        </div>
      </div>

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <div className="row">
            <h2>Transaksi terakhir</h2>
            <Link className="push" href="/transactions/">Semua →</Link>
          </div>
          <div className="list">
            {(data?.recent_transactions ?? []).map((t) => (
              <div className="item" key={t.id}>
                <div className="avatar">{t.type === "income" ? "↓" : t.type === "expense" ? "↑" : "⇄"}</div>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 600, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {t.description || t.wallet}
                  </div>
                  <div className="muted" style={{ fontSize: 12 }}>
                    {t.date} · {t.wallet}
                    {t.status !== "posted" ? ` · ${t.status}` : ""}
                  </div>
                </div>
                <div className="push" style={{ textAlign: "right", fontWeight: 650, whiteSpace: "nowrap" }}>
                  <span className={t.type === "expense" ? "neg" : t.type === "income" ? "pos" : ""}>
                    {t.type === "expense" ? "−" : t.type === "income" ? "+" : ""}
                    {money(t.amount)}
                  </span>
                </div>
              </div>
            ))}
            {(data?.recent_transactions ?? []).length === 0 ? <p className="empty">Belum ada transaksi.</p> : null}
          </div>
        </div>

        <div className="grid" style={{ alignContent: "start" }}>
          <div className="card">
            <div className="row">
              <h2>Target tabungan</h2>
              <Link className="push" href="/goals/">Kelola →</Link>
            </div>
            <div className="list">
              {(data?.goals ?? []).map((g) => {
                const p = pct(g.allocated, g.target_amount);
                return (
                  <div className="item" key={g.id}>
                    <Ring percent={p} />
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontWeight: 600 }}>{g.name}</div>
                      <div className="muted" style={{ fontSize: 12 }}>
                        {money(g.allocated)} dari {money(g.target_amount)}
                      </div>
                    </div>
                  </div>
                );
              })}
              {(data?.goals ?? []).length === 0 ? <p className="empty">Belum ada target.</p> : null}
            </div>
          </div>

          <div className="card">
            <div className="row">
              <h2>Tagihan terdekat</h2>
              <Link className="push" href="/bills/">Kelola →</Link>
            </div>
            <div className="list">
              {(data?.upcoming_bills ?? []).map((b) => (
                <div className="item" key={b.id}>
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 600 }}>{b.name}</div>
                    <div className="muted" style={{ fontSize: 12 }}>jatuh tempo {due(b.due_date)}</div>
                  </div>
                  <div className="push" style={{ fontWeight: 650, whiteSpace: "nowrap" }}>{money(b.amount)}</div>
                </div>
              ))}
              {(data?.upcoming_bills ?? []).length === 0 ? <p className="empty">Tidak ada tagihan belum dibayar.</p> : null}
            </div>
          </div>
        </div>
      </div>

      {s && Number(s.ledger_imbalance) !== 0 ? (
        <p className="err">Peringatan: ledger tidak seimbang ({s.ledger_imbalance}). Buka Laporan → rekonsiliasi.</p>
      ) : null}
    </Shell>
  );
}
