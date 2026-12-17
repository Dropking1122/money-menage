"use client";

import Link from "next/link";
import { Shell, useLoad } from "@/components/Shell";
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

export default function Dashboard() {
  const { data, err } = useLoad<Overview>(() => api("/reports/overview"));

  const s = data?.summary;
  const pct = (a: string, t: string) => {
    const ta = Number(t);
    return ta > 0 ? Math.min(100, Math.round((Number(a) / ta) * 100)) : 0;
  };

  return (
    <Shell title="Ringkasan" subtitle={s ? `Periode ${s.start} sampai ${s.end}` : "Memuat data…"}>
      {err ? <p className="err">{err}</p> : null}

      <div className="grid c4">
        <div className="card stat">
          <div className="label">Total aset</div>
          <div className="value">{money(s?.total_assets)}</div>
        </div>
        <div className="card stat">
          <div className="label">Tersedia</div>
          <div className="value">{money(s?.free_balance)}</div>
        </div>
        <div className="card stat">
          <div className="label">Dialokasikan</div>
          <div className="value">{money(s?.allocated)}</div>
        </div>
        <div className="card stat">
          <div className="label">Dompet aktif</div>
          <div className="value">{s?.active_wallets ?? 0}</div>
        </div>
      </div>

      <div className="grid c3" style={{ marginTop: 14 }}>
        <div className="card stat">
          <div className="label">Pemasukan bulan ini</div>
          <div className="value pos">{money(s?.income)}</div>
        </div>
        <div className="card stat">
          <div className="label">Pengeluaran bulan ini</div>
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
            <h2>Transaksi terakhir</h2>
            <Link className="push" href="/transactions/">Semua →</Link>
          </div>
          <table>
            <thead>
              <tr>
                <th>Tanggal</th>
                <th>Keterangan</th>
                <th className="num">Jumlah</th>
              </tr>
            </thead>
            <tbody>
              {(data?.recent_transactions ?? []).map((t) => (
                <tr key={t.id}>
                  <td className="muted">{t.date}</td>
                  <td>
                    <span className={"tag " + t.type}>{t.type}</span> {t.description || t.wallet}
                    {t.status === "void" ? <span className="tag void"> void</span> : null}
                  </td>
                  <td className={"num " + (t.type === "expense" ? "neg" : "pos")}>
                    {t.type === "expense" ? "−" : "+"}
                    {money(t.amount)}
                  </td>
                </tr>
              ))}
              {(data?.recent_transactions ?? []).length === 0 ? (
                <tr>
                  <td colSpan={3} className="muted">Belum ada transaksi.</td>
                </tr>
              ) : null}
            </tbody>
          </table>
        </div>

        <div className="grid">
          <div className="card">
            <div className="row">
              <h2>Tagihan terdekat</h2>
              <Link className="push" href="/bills/">Kelola →</Link>
            </div>
            <table>
              <tbody>
                {(data?.upcoming_bills ?? []).map((b) => (
                  <tr key={b.id}>
                    <td>
                      {b.name}
                      <div className="muted" style={{ fontSize: 12 }}>jatuh tempo {b.due_date}</div>
                    </td>
                    <td className="num">{money(b.amount)}</td>
                  </tr>
                ))}
                {(data?.upcoming_bills ?? []).length === 0 ? (
                  <tr>
                    <td className="muted">Tidak ada tagihan belum dibayar.</td>
                  </tr>
                ) : null}
              </tbody>
            </table>
          </div>

          <div className="card">
            <div className="row">
              <h2>Target tabungan</h2>
              <Link className="push" href="/goals/">Kelola →</Link>
            </div>
            {(data?.goals ?? []).map((g) => (
              <div key={g.id} style={{ marginBottom: 12 }}>
                <div className="row" style={{ fontSize: 14 }}>
                  <span>{g.name}</span>
                  <span className="push muted">
                    {money(g.allocated)} / {money(g.target_amount)}
                  </span>
                </div>
                <div className="bar" style={{ marginTop: 6 }}>
                  <span style={{ width: pct(g.allocated, g.target_amount) + "%" }} />
                </div>
              </div>
            ))}
            {(data?.goals ?? []).length === 0 ? <p className="muted">Belum ada target.</p> : null}
          </div>
        </div>
      </div>

      {s && Number(s.ledger_imbalance) !== 0 ? (
        <p className="err">Peringatan: ledger tidak seimbang ({s.ledger_imbalance}). Periksa laporan.</p>
      ) : null}
    </Shell>
  );
}
