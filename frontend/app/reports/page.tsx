"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { Bars, Donut, FlowChart, Ring } from "@/components/Charts";
import { ChevronDown, Filter } from "@/components/Icons";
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

const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const PRESETS = [
  { id: "1m", label: "Bulan ini", r: () => { const n = new Date(); return [iso(new Date(n.getFullYear(), n.getMonth(), 1)), iso(n)]; } },
  { id: "3m", label: "3 bulan", r: () => { const n = new Date(); return [iso(new Date(n.getFullYear(), n.getMonth() - 2, 1)), iso(n)]; } },
  { id: "1y", label: "1 tahun", r: () => { const n = new Date(); return [iso(new Date(n.getFullYear(), 0, 1)), iso(n)]; } },
  { id: "all", label: "Semua", r: () => ["", ""] },
];

export default function ReportsPage() {
  const [start, setStart] = useState("");
  const [end, setEnd] = useState("");
  const [interval, setInterval] = useState("day");
  const [wallet, setWallet] = useState("");
  const [member, setMember] = useState("");
  const [preset, setPreset] = useState("all");
  const [showFilter, setShowFilter] = useState(false);

  const wl = useLoad<{ id: string; name: string }[]>(() => api("/wallets"));
  const ml = useLoad<{ id: string; name: string }[]>(() => api("/members"));

  const qs = new URLSearchParams();
  if (start) qs.set("start", start);
  if (end) qs.set("end", end);
  if (wallet) qs.set("wallet", wallet);
  if (member) qs.set("member", member);
  qs.set("interval", interval);
  const q = qs.toString();

  const { data: s, err: serr } = useLoad<Summary>(() => api("/reports/summary?" + q), [q]);
  const { data: c, err: cerr } = useLoad<Charts>(() => api("/reports/charts?" + q), [q]);
  const { data: rec } = useLoad<Reconcile>(() => api("/reports/reconciliation"));
  const { data: mem } = useLoad<MemberRow[]>(() => api("/reports/members?" + q), [q]);

  const applyPreset = (id: string) => {
    setPreset(id);
    const p = PRESETS.find((x) => x.id === id);
    if (!p) return;
    const [a, b] = p.r();
    setStart(a); setEnd(b);
  };

  const activeFilters = [wallet, member].filter(Boolean).length + (start || end ? 1 : 0);

  return (
    <Shell title="Laporan" subtitle={s ? `${s.start} — ${s.end}` : "Arus kas, komposisi, tabungan"}>
      <div className="chips">
        {PRESETS.map((p) => (
          <button key={p.id} className={"chip" + (preset === p.id ? " on" : "")} onClick={() => applyPreset(p.id)}>{p.label}</button>
        ))}
        <button className="chip" onClick={() => window.print()}>Cetak</button>
        <button className={"chip" + (showFilter ? " on" : "")} onClick={() => setShowFilter(!showFilter)}>
          <Filter /> Filter{activeFilters ? ` (${activeFilters})` : ""}
        </button>
      </div>

      {showFilter ? (
        <div className="card" style={{ marginBottom: 14 }}>
          <div className="form">
            <div><label htmlFor="dari-1">Dari</label><input id="dari-1" type="date" value={start} onChange={(e) => { setStart(e.target.value); setPreset(""); }} /></div>
            <div><label htmlFor="sampai-2">Sampai</label><input id="sampai-2" type="date" value={end} onChange={(e) => { setEnd(e.target.value); setPreset(""); }} /></div>
            <div>
              <label htmlFor="dompet-3">Dompet</label>
              <select id="dompet-3" value={wallet} onChange={(e) => setWallet(e.target.value)}>
                <option value="">Semua dompet</option>
                {(wl.data ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
            </div>
            <div>
              <label htmlFor="anggota-4">Anggota</label>
              <select id="anggota-4" value={member} onChange={(e) => setMember(e.target.value)}>
                <option value="">Semua anggota</option>
                {(ml.data ?? []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
              </select>
            </div>
            <div>
              <label htmlFor="kelompokkan-5">Kelompokkan</label>
              <select id="kelompokkan-5" value={interval} onChange={(e) => setInterval(e.target.value)}>
                <option value="day">Harian</option>
                <option value="week">Mingguan</option>
                <option value="month">Bulanan</option>
                <option value="year">Tahunan</option>
              </select>
            </div>
            <div>
              <button className="ghost block" onClick={() => { setStart(""); setEnd(""); setWallet(""); setMember(""); setPreset("all"); }}>
                Reset filter
              </button>
            </div>
          </div>
        </div>
      ) : null}

      {serr ? <p className="err">{serr}</p> : null}

      {s ? (
        <div className="grid c4">
          <div className="card stat"><div className="label">Pemasukan</div><div className="value pos sm">{money(s.income)}</div></div>
          <div className="card stat"><div className="label">Pengeluaran</div><div className="value neg sm">{money(s.expense)}</div></div>
          <div className="card stat"><div className="label">Transfer</div><div className="value sm">{money(s.transfer)}</div></div>
          <div className="card stat"><div className="label">Total aset</div><div className="value sm">{money(s.total_assets)}</div></div>
        </div>
      ) : null}

      {cerr ? <p className="err">{cerr}</p> : null}

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Uang masuk &amp; keluar</h2>
          <div className="legend row push">
            <span className="row"><i className="dot" style={{ background: "var(--pos)" }} /> Masuk</span>
            <span className="row"><i className="dot" style={{ background: "var(--neg)" }} /> Keluar</span>
          </div>
        </div>
        <FlowChart rows={c?.cash_flow ?? []} height={190} />
      </div>

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <h2>Keluar untuk apa</h2>
          <Donut rows={c?.expenses_by_category ?? []} />
          <div className="hr" />
          <Bars rows={c?.expenses_by_category ?? []} max={6} />
        </div>

        <div className="card">
          <h2>Uang di tiap dompet</h2>
          <Bars rows={(c?.wallets ?? []).map((w) => ({ name: w.name, amount: w.balance }))} max={10} />
          <div className="hr" />
          <div className="list">
            {(c?.wallets ?? []).map((w, i) => (
              <div className="item stagger-item" key={w.id} style={{ ["--i" as any]: i }}>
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
          <h2>Per anggota</h2>
          {(mem ?? []).length === 0 ? <p className="empty">Belum ada data.</p> : null}
          <div className="list">
            {(mem ?? []).map((m, i) => (
              <div className="item stagger-item" key={i} style={{ ["--i" as any]: i }}>
                <div className="avatar">{(m.member || "K")[0]}</div>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 600 }}>{m.member || "Keluarga"}</div>
                  <div className="muted" style={{ fontSize: 12 }}>masuk {money(m.income)} · keluar {money(m.expense)}</div>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="card">
          <h2>Tabungan</h2>
          <div className="list">
            {(c?.savings ?? []).map((g, i) => (
              <div className="item stagger-item" key={g.id} style={{ ["--i" as any]: i }}>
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
      </div>

      <div className="card" style={{ marginTop: 14 }}>
        <div className="row">
          <h2>Pemeriksaan pembukuan</h2>
          {rec ? (
            <span className={"tag push " + (rec.balanced ? "posted" : "expense")}>
              {rec.balanced ? "seimbang" : "selisih " + money(rec.difference)}
            </span>
          ) : null}
        </div>
        <div style={{ overflowX: "auto" }}>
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
        </div>
        {rec ? (
          <p className="muted" style={{ fontSize: 12, marginTop: 8 }}>
            Total debit {money(rec.debit)} = kredit {money(rec.credit)}. Selisih {money(rec.difference)}.
          </p>
        ) : null}
      </div>
    </Shell>
  );
}
