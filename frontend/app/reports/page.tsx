"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { Donut, FlowChart, Ring } from "@/components/Charts";
import { api, money } from "@/lib/api";

type Summary = {
  start: string; end: string;
  income: string; expense: string; transfer: string; net: string;
  total_assets: string; allocated: string; free_balance: string;
  active_wallets: number; ledger_imbalance: string;
};
type Charts = {
  cash_flow: { period: string; income: string; expense: string; net: string }[];
  expenses_by_category: { name: string; amount: string; count: number }[];
  wallets: { id: string; name: string; balance: string; allocated: string; free_balance: string }[];
  savings: { id: string; name: string; status: string; target_amount: string; target_date: string | null; allocated: string; remaining: string; percent: string }[];
};
type Reconcile = { debit: string; credit: string; difference: string; balanced: boolean; accounts: { code: string; name: string; account_type: string; debit: string; credit: string; balance: string }[] };
type MemberRow = { member: string | null; income: string; expense: string };

export default function ReportsPage() {
  const [start, setStart] = useState("");
  const [end, setEnd] = useState("");
  const [interval, setInterval] = useState("month");

  const qs = new URLSearchParams();
  if (start) qs.set("start", start);
  if (end) qs.set("end", end);
  qs.set("interval", interval);

  const { data: s, err: serr } = useLoad<Summary>(() => api("/reports/summary?" + qs.toString()), [start, end]);
  const { data: c, err: cerr } = useLoad<Charts>(() => api("/reports/charts?" + qs.toString()), [start, end, interval]);
  const { data: rec } = useLoad<Reconcile>(() => api("/reports/reconciliation"));
  const { data: mem } = useLoad<MemberRow[]>(() => api("/reports/members?" + qs.toString()), [start, end]);

  return (
    <Shell title="Laporan" subtitle="Arus kas, komposisi, tabungan, dan rekonsiliasi ledger.">
      <div className="card">
        <div className="form">
          <div>
            <label>Dari</label>
            <input type="date" value={start} onChange={(e) => setStart(e.target.value)} />
          </div>
          <div>
            <label>Sampai</label>
            <input type="date" value={end} onChange={(e) => setEnd(e.target.value)} />
          </div>
          <div>
            <label>Kelompokkan</label>
            <select value={interval} onChange={(e) => setInterval(e.target.value)}>
              <option value="day">Harian</option>
              <option value="week">Mingguan</option>
              <option value="month">Bulanan</option>
              <option value="year">Tahunan</option>
            </select>
          </div>
          <div>
            <button className="ghost block" onClick={() => { setStart(""); setEnd(""); }}>Reset</button>
          </div>
        </div>
      </div>

      {serr ? <p className="err">{serr}</p> : null}
      {s ? (
        <div className="grid c4" style={{ marginTop: 14 }}>
          <div className="card stat"><div className="label">Pemasukan</div><div className="value pos sm">{money(s.income)}</div></div>
          <div className="card stat"><div className="label">Pengeluaran</div><div className="value neg sm">{money(s.expense)}</div></div>
          <div className="card stat"><div className="label">Transfer</div><div className="value sm">{money(s.transfer)}</div></div>
          <div className="card stat"><div className="label">Total aset</div><div className="value sm">{money(s.total_assets)}</div></div>
        </div>
      ) : null}

      {cerr ? <p className="err">{cerr}</p> : null}

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <div className="row">
            <h2>Arus kas</h2>
            <span className="push muted" style={{ fontSize: 12 }}>
              {c?.cash_flow.length ? `${c.cash_flow.length} periode` : ""}
            </span>
          </div>
          <FlowChart rows={c?.cash_flow ?? []} />
        </div>

        <div className="card">
          <h2>Pengeluaran per kategori</h2>
          <Donut rows={c?.expenses_by_category ?? []} />
        </div>

        <div className="card">
          <h2>Saldo per dompet</h2>
          <div className="list">
            {(c?.wallets ?? []).map((w) => (
              <div className="item" key={w.id}>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 600 }}>{w.name}</div>
                  <div className="muted" style={{ fontSize: 12 }}>tersedia {money(w.free_balance)}</div>
                </div>
                <div className="push" style={{ fontWeight: 650, whiteSpace: "nowrap" }}>{money(w.balance)}</div>
              </div>
            ))}
            {(c?.wallets ?? []).length === 0 ? <p className="empty">Belum ada dompet.</p> : null}
          </div>
        </div>

        <div className="card">
          <h2>Laporan anggota</h2>
          {(mem ?? []).length === 0 ? <p className="empty">Belum ada data.</p> : null}
          <div className="list">
            {(mem ?? []).map((m, i) => (
              <div className="item" key={i}>
                <div className="avatar">{(m.member || "K")[0]}</div>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 600 }}>{m.member || "Keluarga"}</div>
                  <div className="muted" style={{ fontSize: 12 }}>masuk {money(m.income)} · keluar {money(m.expense)}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <h2>Progres tabungan</h2>
          <div className="list">
            {(c?.savings ?? []).map((g) => (
              <div className="item" key={g.id}>
                <Ring percent={Number(g.percent)} />
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 600 }}>{g.name}</div>
                  <div className="muted" style={{ fontSize: 12 }}>
                    {money(g.allocated)} / {money(g.target_amount)} · kurang {money(g.remaining)}
                  </div>
                </div>
                {g.target_date ? <span className="tag push">{g.target_date}</span> : null}
              </div>
            ))}
            {(c?.savings ?? []).length === 0 ? <p className="empty">Belum ada target tabungan.</p> : null}
          </div>
        </div>

        <div className="card">
          <div className="row">
            <h2>Rekonsiliasi ledger</h2>
            {rec ? (
              <span className={"tag push " + (rec.balanced ? "posted" : "expense")}>
                {rec.balanced ? "seimbang" : "selisih " + money(rec.difference)}
              </span>
            ) : null}
          </div>
          <table>
            <thead>
              <tr><th>Akun</th><th className="num">Debit</th><th className="num">Kredit</th><th className="num">Saldo</th></tr>
            </thead>
            <tbody>
              {(rec?.accounts ?? []).map((a) => (
                <tr key={a.code}>
                  <td>
                    {a.name}
                    <div className="muted" style={{ fontSize: 11 }}>{a.code} · {a.account_type}</div>
                  </td>
                  <td className="num">{money(a.debit)}</td>
                  <td className="num">{money(a.credit)}</td>
                  <td className="num">{money(a.balance)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {rec ? (
            <p className="muted" style={{ fontSize: 12, marginTop: 8 }}>
              Total debit {money(rec.debit)} = kredit {money(rec.credit)}. Selisih {money(rec.difference)}.
            </p>
          ) : null}
        </div>
      </div>
    </Shell>
  );
}
