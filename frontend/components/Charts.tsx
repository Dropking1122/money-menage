"use client";

/** Grafik SVG buatan sendiri — tanpa dependensi chart library. */

const PALETTE = ["#0f766e", "#f59e0b", "#6366f1", "#ef4444", "#14b8a6", "#8b5cf6", "#0ea5e9", "#84cc16", "#ec4899", "#f97316"];

export function short(v: number): string {
  const n = Math.abs(v);
  if (n >= 1e9) return (v / 1e9).toLocaleString("id-ID", { maximumFractionDigits: 1 }) + " M";
  if (n >= 1e6) return (v / 1e6).toLocaleString("id-ID", { maximumFractionDigits: 1 }) + " jt";
  if (n >= 1e3) return (v / 1e3).toLocaleString("id-ID", { maximumFractionDigits: 0 }) + " rb";
  return v.toLocaleString("id-ID", { maximumFractionDigits: 0 });
}

/** Bar pemasukan vs pengeluaran per periode. */
export function FlowChart({
  rows,
}: {
  rows: { period: string; income: string | number; expense: string | number }[];
}) {
  if (rows.length === 0) return <p className="empty">Belum ada data arus kas.</p>;
  const max = Math.max(1, ...rows.flatMap((r) => [Number(r.income), Number(r.expense)]));
  const W = 340, H = 150, pad = 26, gap = 6;
  const slot = (W - pad) / rows.length;
  const bw = Math.max(3, (slot - gap) / 2);
  const label = (p: string) => {
    const d = new Date(p);
    if (isNaN(d.getTime())) return p;
    return d.toLocaleDateString("id-ID", { month: "short" });
  };
  const y = (v: number) => H - 18 - (v / max) * (H - 34);
  return (
    <svg className="chart" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Grafik arus kas">
      {[0.25, 0.5, 0.75, 1].map((g) => (
        <line key={g} x1={pad} x2={W} y1={y(max * g)} y2={y(max * g)} stroke="currentColor" strokeOpacity=".12" strokeDasharray="3 4" />
      ))}
      {rows.map((r, i) => {
        const x = pad + i * slot;
        return (
          <g key={r.period + i}>
            <rect x={x} y={y(Number(r.income))} width={bw} height={H - 18 - y(Number(r.income))} rx="3" fill="#0f766e" />
            <rect x={x + bw + 2} y={y(Number(r.expense))} width={bw} height={H - 18 - y(Number(r.expense))} rx="3" fill="#ef4444" opacity=".85" />
            {(rows.length <= 8 || i % Math.ceil(rows.length / 8) === 0) && (
              <text x={x + bw} y={H - 5} textAnchor="middle">{label(r.period)}</text>
            )}
          </g>
        );
      })}
      <text x={pad} y={10}>{short(max)}</text>
    </svg>
  );
}

/** Donut proporsi; rows = {name, amount}. */
export function Donut({ rows, size = 132 }: { rows: { name: string | null; amount: string | number }[]; size?: number }) {
  const data = rows.filter((r) => Number(r.amount) > 0);
  const total = data.reduce((a, r) => a + Number(r.amount), 0);
  if (total === 0) return <p className="empty">Belum ada data.</p>;
  const r = 40, c = 2 * Math.PI * r;
  let acc = 0;
  return (
    <div className="ring-wrap">
      <svg width={size} height={size} viewBox="0 0 100 100" role="img" aria-label="Proporsi pengeluaran">
        <circle cx="50" cy="50" r={r} fill="none" stroke="currentColor" strokeOpacity=".1" strokeWidth="16" />
        {data.slice(0, 8).map((s, i) => {
          const frac = Number(s.amount) / total;
          const el = (
            <circle
              key={i}
              cx="50" cy="50" r={r} fill="none"
              stroke={PALETTE[i % PALETTE.length]}
              strokeWidth="16"
              strokeDasharray={`${frac * c} ${c}`}
              strokeDashoffset={-acc * c}
              transform="rotate(-90 50 50)"
            />
          );
          acc += frac;
          return el;
        })}
        <text x="50" y="48" textAnchor="middle" fontSize="10" fill="currentColor" opacity=".6">total</text>
        <text x="50" y="61" textAnchor="middle" fontSize="11" fontWeight="700" fill="currentColor">{short(total)}</text>
      </svg>
      <div className="donut-legend" style={{ flex: 1 }}>
        {data.slice(0, 6).map((s, i) => (
          <div className="r" key={i}>
            <span className="dot" style={{ background: PALETTE[i % PALETTE.length] }} />
            <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{s.name || "Tanpa kategori"}</span>
            <span className="push muted" style={{ marginLeft: "auto" }}>{Math.round((Number(s.amount) / total) * 100)}%</span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Cincin progres target tabungan. */
export function Ring({ percent, size = 54, label }: { percent: number; size?: number; label?: string }) {
  const p = Math.max(0, Math.min(100, percent));
  const r = 20, c = 2 * Math.PI * r;
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" role="img" aria-label={`progres ${Math.round(p)}%`}>
      <circle cx="24" cy="24" r={r} fill="none" stroke="currentColor" strokeOpacity=".14" strokeWidth="5" />
      <circle
        cx="24" cy="24" r={r} fill="none" stroke="var(--brand)" strokeWidth="5"
        strokeLinecap="round" strokeDasharray={`${(p / 100) * c} ${c}`}
        transform="rotate(-90 24 24)"
      />
      <text x="24" y="27" textAnchor="middle" fontSize="10" fontWeight="700" fill="currentColor">
        {Math.round(p)}{label ?? "%"}
      </text>
    </svg>
  );
}
