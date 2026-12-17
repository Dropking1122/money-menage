"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { api, money } from "@/lib/api";

type Charts = {
  cash_flow: { period: string; income: string; expense: string; net: string }[];
  expenses_by_category: { name: string; amount: string; count: number }[];
  wallets: { id: string; name: string; type: string; balance: string; allocated: string; free_balance: string }[];
};
type Summary = {
  start: string; end: string;
  income: string; expense: string; transfer: string; net: string;
  total_assets: string; allocated: string; free_balance: string;
  active_wallets: number; ledger_imbalance: string;
};

export default function ReportsPage() {
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const qs = new URLSearchParams();
  if (from) qs.set("from", from);
  if (to) qs.set("to", to);

  const { data: s, err: serr } = useLoad<Summary>(() => api("/reports/summary?" + qs.toString()), [from, to]);
  const { data: c, err: cerr } = useLoad<Charts>(() => api("/reports/charts?" + qs.toString()), [from, to]);

  const bars = (max: number, rows: { name: string; amount: string }[]) =>
    rows.map((r) => ({ ...r, w: max > 0 ? Math.round((Number(r.amount) / max) * 100) : 0 }));

  const maxCat = Math.max(1, ...(c?.expenses_by_category ?? []).map((x) => Number(x.amount)));
  const cats = bars(maxCat, c?.expenses_by_category ?? []);
  const maxW = Math.max(1, ...(c?.wallets ?? []).map((x) => Number(x.balance)));
  const wals = bars(maxW, (c?.wallets ?? []).map((w) => ({ name: w.name, amount: w.balance })));
  const maxFlow = Math.max(
    1,
    ...(c?.cash_flow ?? []).flatMap((f) => [Number(f.income), Number(f.expense)])
  );
  const flow = bars(maxFlow, (c?.cash_flow ?? []).map((f) => ({ name: f.period + " (masuk)", amount: f.income })));

  const apply = (e: React.FormEvent) => {
    e.preventDefault();
  };

  return (
    <Shell title="Laporan" subtitle="Ringkasan, arus kas, dan komposisi pengeluaran.">
      <form className="card" onSubmit={apply}>
        <div className="row">
          <h2 style={{ margin: 0 }}>Periode</h2>
          <div className="push row">
            <input type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
            <input type="date" value={to} onChange={(e) => setTo(e.target.value)} />
            <button type="submit" className="small">Terapkan</button>
          </div>
        </div>
      </form>

      {serr ? <p className="err">{serr}</p> : null}
      {s ? (
        <div className="grid c4">
          <div className="card stat">
            <div className="label">Pemasukan</div>
            <div className="value pos">{money(s.income)}</div>
          </div>
          <div className="card stat">
            <div className="label">Pengeluaran</div>
            <div className="value neg">{money(s.expense)}</div>
          </div>
          <div className="card stat">
            <div className="label">Transfer</div>
            <div className="value">{money(s.transfer)}</div>
          </div>
          <div className="card stat">
            <div className="label">Total aset</div>
            <div className="value">{money(s.total_assets)}</div>
          </div>
        </div>
      ) : null}

      {cerr ? <p className="err">{cerr}</p> : null}

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <h2>Pengeluaran per kategori</h2>
          {cats.length === 0 ? <p className="muted">Belum ada data.</p> : null}
          {cats.map((x) => (
            <div key={x.name} style={{ marginBottom: 8 }}>
              <div className="row" style={{ fontSize: 13 }}>
                <span>{x.name || "Tanpa kategori"}</span>
                <span className="push muted">{money(x.amount)}</span>
              </div>
              <div className="bar">
                <span style={{ width: x.w + "%" }} />
              </div>
            </div>
          ))}
        </div>

        <div className="card">
          <h2>Saldo per dompet</h2>
          {wals.length === 0 ? <p className="muted">Belum ada data.</p> : null}
          {wals.map((x) => (
            <div key={x.name} style={{ marginBottom: 8 }}>
              <div className="row" style={{ fontSize: 13 }}>
                <span>{x.name}</span>
                <span className="push muted">{money(x.amount)}</span>
              </div>
              <div className="bar">
                <span style={{ width: x.w + "%" }} />
              </div>
            </div>
          ))}
        </div>

        <div className="card wide">
          <h2>Arus kas (12 bulan terakhir)</h2>
          {(c?.cash_flow ?? []).length === 0 ? <p className="muted">Belum ada data.</p> : null}
          <table>
            <thead>
              <tr>
                <th>Bulan</th>
                <th className="num">Masuk</th>
                <th className="num">Keluar</th>
                <th className="num">Selisih</th>
              </tr>
            </thead>
            <tbody>
              {(c?.cash_flow ?? []).map((f) => (
                <tr key={f.period}>
                  <td>{f.period}</td>
                  <td className="num pos">{money(f.income)}</td>
                  <td className="num neg">{money(f.expense)}</td>
                  <td className={"num " + (Number(f.net) >= 0 ? "pos" : "neg")}>{money(f.net)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="card wide">
          <h2>Keseimbangan ledger</h2>
          {s ? (
            <p>
              <span className={"tag " + (Number(s.ledger_imbalance) === 0 ? "posted" : "expense")}>
                {Number(s.ledger_imbalance) === 0 ? "seimbang" : "tidak seimbang"}
              </span>{" "}
              <span className="muted">selisih {money(s.ledger_imbalance)} antara sisi debit dan kredit.</span>
            </p>
          ) : null}
        </div>
      </div>
    </Shell>
  );
}
