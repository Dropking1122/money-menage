"use client";

import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { Bars, Donut, FlowChart, Ring, Spark, short } from "@/components/Charts";
import { ArrowDown, ArrowRight, ArrowUp, Chevron, Plus, Receipt, Swap, Wallet } from "@/components/Icons";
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
  if (n < 0) return `sudah lewat ${Math.abs(n)} hari`;
  if (n === 0) return "hari ini";
  if (n === 1) return "besok";
  return `${n} hari lagi`;
};

/** Angka yang "berputar" naik ke nilai baru. */
function Roll({ value, className = "" }: { value: number; className?: string }) {
  const [v, setV] = useState(0);
  const from = useRef(0);
  useEffect(() => {
    const a = from.current, b = value, t0 = performance.now(), dur = 750;
    let raf = 0;
    const tick = (t: number) => {
      const k = Math.min(1, (t - t0) / dur);
      const e = 1 - Math.pow(1 - k, 3);
      setV(a + (b - a) * e);
      if (k < 1) raf = requestAnimationFrame(tick);
      else from.current = b;
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [value]);
  return <span className={className}>{money(v)}</span>;
}

export default function Dashboard() {
  const [period, setPeriod] = useState<string>("1m");
  const [from, to] = (PERIODS.find((p) => p.id === period) ?? PERIODS[0]).range();

  const qs = new URLSearchParams();
  if (from) qs.set("start", from);
  if (to) qs.set("end", to);
  qs.set("interval", period === "1m" ? "day" : period === "3m" ? "week" : "month");

  const qstr = qs.toString();
  const { data, err } = useLoad<Overview>(() => api("/reports/overview?" + qstr), [qstr]);
  const { data: ch } = useLoad<Charts>(() => api("/reports/charts?" + qstr), [qstr]);

  const s = data?.summary;
  const flow = ch?.cash_flow ?? [];
  const net = Number(s?.net ?? 0);
  const ratio = Number(s?.income ?? 0) > 0 ? (Number(s?.expense ?? 0) / Number(s?.income ?? 1)) * 100 : 0;
  const bills = (data?.upcoming_bills ?? []).filter((b) => b.status !== "paid");
  const late = bills.filter((b) => new Date(b.due_date + "T00:00:00").getTime() < Date.now());
  const soonTotal = bills
    .filter((b) => (new Date(b.due_date + "T00:00:00").getTime() - Date.now()) / 86400000 <= 7)
    .reduce((a, b) => a + Number(b.amount), 0);

  return (
    <Shell title="Ringkasan" subtitle={s ? `${s.start} sampai ${s.end}` : "Memuat…"}>
      {err ? <p className="err">{err}</p> : null}

      <div className="chips" role="tablist" aria-label="Rentang waktu">
        {PERIODS.map((p) => (
          <button key={p.id} role="tab" aria-selected={period === p.id}
            className={"chip" + (period === p.id ? " on" : "")} onClick={() => setPeriod(p.id)}>
            {p.label}
          </button>
        ))}
      </div>

      <div className="card hero hero-2 vt-hero">
        <div className="hero-glow" aria-hidden="true" />
        <div className="hero-glow two" aria-hidden="true" />
        <div className="hero-top">
          <div>
            <div className="label">Total uang/aset</div>
            <div className="value big"><Roll value={Number(s?.total_assets ?? 0)} /></div>
            <div className="hero-sub">Tersedia {money(s?.free_balance)}</div>
          </div>
          <div className="hero-ring">
            <Ring percent={ratio} size={56} label="" />
            <small>dipakai</small>
          </div>
        </div>
        <Spark values={flow.length > 1 ? flow.map((f) => Number(f.income) - Number(f.expense)) : [0, net]} tone="rgba(255,255,255,.9)" />
        <div className="hero-foot">
          <span className="pill-soft">Disimpan {short(Number(s?.allocated ?? 0))}</span>
          <span className="pill-soft">{s?.active_wallets ?? 0} dompet</span>
          <span className="pill-soft">Sisa {short(Number(s?.net ?? 0))}</span>
        </div>
      </div>

      <div className="grid c3 compact" style={{ marginTop: 12 }}>
        <div className="card stat tile pos">
          <span className="tile-ico"><ArrowDown /></span>
          <div>
            <div className="label">Uang masuk</div>
            <div className="value pos"><Roll value={Number(s?.income ?? 0)} /></div>
          </div>
          <Spark values={flow.map((f) => Number(f.income))} tone="var(--pos)" />
        </div>
        <div className="card stat tile neg">
          <span className="tile-ico"><ArrowUp /></span>
          <div>
            <div className="label">Uang keluar</div>
            <div className="value neg"><Roll value={Number(s?.expense ?? 0)} /></div>
          </div>
          <Spark values={flow.map((f) => Number(f.expense))} tone="var(--neg)" />
        </div>
        <div className="card stat tile net">
          <span className="tile-ico"><Swap /></span>
          <div>
            <div className="label">Sisa uang</div>
            <div className={"value " + (net >= 0 ? "pos" : "neg")}><Roll value={net} /></div>
            <div className={"note " + (net >= 0 ? "pos" : "neg")}>
              {net >= 0 ? "masih ada sisa" : "lebih besar pengeluaran"}
            </div>
          </div>
        </div>
      </div>

      <div className={"card bills-card" + (late.length ? " alert" : "")} style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Tagihan yang harus dibayar</h2>
          <Link className="push link-arrow" href="/bills/">Lihat semua <Chevron /></Link>
        </div>
        {bills.length === 0 ? (
          <p className="ok-line">Aman, tidak ada tagihan yang belum dibayar.</p>
        ) : (
          <>
            {soonTotal > 0 ? (
              <div className="bills-sum">
                Perlu disiapkan <b>{money(soonTotal)}</b> untuk 7 hari ke depan
              </div>
            ) : null}
            <div className="list">
              {bills.slice(0, 4).map((b, i) => {
                const isLate = new Date(b.due_date + "T00:00:00").getTime() < Date.now();
                return (
                  <div className="item stagger-item" key={b.id} style={{ ["--i" as any]: i }}>
                    <span className={"avatar " + (isLate ? "neg" : "warn")}><Receipt /></span>
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontWeight: 620 }}>{b.name}</div>
                      <div className={"muted" + (isLate ? " neg" : "")} style={{ fontSize: 12 }}>jatuh tempo {due(b.due_date)}</div>
                    </div>
                    <div className="push" style={{ fontWeight: 650, whiteSpace: "nowrap" }}>{money(b.amount)}</div>
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Uang masuk & keluar</h2>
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
            <h2>Keluar untuk apa</h2>
            <Link className="push link-arrow" href="/reports/">Detail <Chevron /></Link>
          </div>
          <Donut rows={ch?.expenses_by_category ?? []} />
          <div className="hr" />
          <Bars rows={ch?.expenses_by_category ?? []} max={4} />
        </div>

        <div className="card">
          <div className="row">
            <h2>Tabungan</h2>
            <Link className="push link-arrow" href="/goals/">Kelola <Chevron /></Link>
          </div>
          <div className="list">
            {(data?.goals ?? []).map((g, i) => {
              const p = pct(g.allocated, g.target_amount);
              return (
                <div className="item stagger-item" key={g.id} style={{ ["--i" as any]: i }}>
                  <Ring percent={p} />
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 620 }}>{g.name}</div>
                    <div className="muted" style={{ fontSize: 12 }}>{money(g.allocated)} dari {money(g.target_amount)}</div>
                    <div className="bar thin"><span style={{ width: p + "%" }} /></div>
                  </div>
                </div>
              );
            })}
            {(data?.goals ?? []).length === 0 ? <p className="empty">Belum ada tabungan.</p> : null}
          </div>
        </div>
      </div>

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Catatan terakhir</h2>
          <Link className="push link-arrow" href="/transactions/">Semua <Chevron /></Link>
        </div>
        <div className="list">
          {(data?.recent_transactions ?? []).map((t, i) => {
            const cls = t.type === "income" ? "pos" : t.type === "expense" ? "neg" : "info";
            return (
              <div className="item stagger-item" key={t.id} style={{ ["--i" as any]: i }}>
                <div className={"avatar " + cls}>
                  {t.type === "income" ? <ArrowDown /> : t.type === "expense" ? <ArrowUp /> : <Swap />}
                </div>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 620, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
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
            );
          })}
          {(data?.recent_transactions ?? []).length === 0 ? <p className="empty">Belum ada catatan.</p> : null}
        </div>
      </div>

      <div className="quick grid c3" style={{ marginTop: 14 }}>
        <Link href="/add/" className="card quick-card">
          <span className="avatar brand-soft"><Plus /></span>
          <b>Catat cepat</b>
          <small>Simpan uang masuk atau keluar</small>
          <ArrowRight className="quick-go" />
        </Link>
        <Link href="/transactions/" className="card quick-card">
          <span className="avatar brand-soft"><Receipt /></span>
          <b>Riwayat</b>
          <small>Cari, saring, lihat bukti</small>
          <ArrowRight className="quick-go" />
        </Link>
        <Link href="/wallets/" className="card quick-card">
          <span className="avatar brand-soft"><Wallet /></span>
          <b>Dompet</b>
          <small>Saldo tiap tempat uang</small>
          <ArrowRight className="quick-go" />
        </Link>
      </div>

      {s && Number(s.ledger_imbalance) !== 0 ? (
        <p className="err">Ada selisih pembukuan {money(s.ledger_imbalance)}. Buka Laporan lalu cek bagian rekonsiliasi.</p>
      ) : null}
    </Shell>
  );
}
