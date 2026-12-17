"use client";

/** Grafik SVG buatan sendiri — tanpa dependensi chart library. */

import { useId } from "react";

export const PALETTE = ["#0f766e", "#f59e0b", "#6366f1", "#ef4444", "#14b8a6", "#8b5cf6", "#0ea5e9", "#84cc16", "#ec4899", "#f97316"];

export function short(v: number): string {
  const n = Math.abs(v);
  if (n >= 1e9) return (v / 1e9).toLocaleString("id-ID", { maximumFractionDigits: 1 }) + " M";
  if (n >= 1e6) return (v / 1e6).toLocaleString("id-ID", { maximumFractionDigits: 1 }) + " jt";
  if (n >= 1e3) return (v / 1e3).toLocaleString("id-ID", { maximumFractionDigits: 0 }) + " rb";
  return v.toLocaleString("id-ID", { maximumFractionDigits: 0 });
}

type Pt = [number, number];

/** Kurva halus Catmull-Rom -> bezier. */
function smooth(pts: Pt[]): string {
  if (pts.length < 2) return "";
  let d = `M${pts[0][0]},${pts[0][1]}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i - 1] ?? pts[i];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[i + 2] ?? p2;
    const c1x = p1[0] + (p2[0] - p0[0]) / 6;
    const c1y = p1[1] + (p2[1] - p0[1]) / 6;
    const c2x = p2[0] - (p3[0] - p1[0]) / 6;
    const c2y = p2[1] - (p3[1] - p1[1]) / 6;
    d += ` C${c1x},${c1y} ${c2x},${c2y} ${p2[0]},${p2[1]}`;
  }
  return d;
}

/** Area + garis pemasukan vs pengeluaran per periode. */
export function FlowChart({
  rows,
  height = 168,
}: {
  rows: { period: string; income: string | number; expense: string | number }[];
  height?: number;
}) {
  const uid = useId().replace(/:/g, "");
  if (rows.length === 0) return <p className="empty">Belum ada data arus kas.</p>;

  const W = 360, H = height, padL = 6, padR = 6, padB = 20, padT = 12;
  const max = Math.max(1, ...rows.flatMap((r) => [Number(r.income), Number(r.expense)]));
  const step = rows.length > 1 ? (W - padL - padR) / (rows.length - 1) : 0;
  const x = (i: number) => padL + i * step;
  const y = (v: number) => padT + (1 - v / max) * (H - padT - padB);

  const inc = rows.map((r, i) => [x(i), y(Number(r.income))] as Pt);
  const exp = rows.map((r, i) => [x(i), y(Number(r.expense))] as Pt);
  const area = (pts: Pt[]) => `${smooth(pts)} L${pts[pts.length - 1][0]},${H - padB} L${pts[0][0]},${H - padB} Z`;

  return (
    <svg className="chart flow" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Grafik arus kas">
      <defs>
        <linearGradient id={"gi" + uid} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="var(--pos)" stopOpacity=".38" />
          <stop offset="100%" stopColor="var(--pos)" stopOpacity="0" />
        </linearGradient>
        <linearGradient id={"ge" + uid} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="var(--neg)" stopOpacity=".3" />
          <stop offset="100%" stopColor="var(--neg)" stopOpacity="0" />
        </linearGradient>
      </defs>

      {[0.25, 0.5, 0.75, 1].map((g) => (
        <line key={g} x1={padL} x2={W - padR} y1={y(max * g)} y2={y(max * g)}
          stroke="currentColor" strokeOpacity=".1" strokeDasharray="2 5" />
      ))}

      <path d={area(exp)} fill={"url(#ge" + uid + ")"} className="fade-in" />
      <path d={area(inc)} fill={"url(#gi" + uid + ")"} className="fade-in" />
      <path d={smooth(exp)} pathLength={1} fill="none" stroke="var(--neg)" strokeWidth="2" strokeLinecap="round" opacity=".9" className="draw" />
      <path d={smooth(inc)} pathLength={1} fill="none" stroke="var(--pos)" strokeWidth="2.4" strokeLinecap="round" className="draw" />

      {rows.map((r, i) =>
        rows.length <= 10 || i % Math.ceil(rows.length / 8) === 0 ? (
          <text key={i} x={x(i)} y={H - 5} textAnchor="middle" className="axis">
            {(() => {
              const d = new Date(r.period);
              return isNaN(d.getTime()) ? r.period : d.toLocaleDateString("id-ID", { day: "2-digit", month: "short" });
            })()}
          </text>
        ) : null
      )}
      <circle cx={inc[inc.length - 1][0]} cy={inc[inc.length - 1][1]} r="3.4" fill="var(--pos)" className="pulse-dot" />
    </svg>
  );
}

/** Batang horizontal — komposisi saldo / pengeluaran. */
export function Bars({ rows, max: maxRows = 6 }: { rows: { name: string | null; amount: string | number }[]; max?: number }) {
  const data = rows.filter((r) => Number(r.amount) > 0).slice(0, maxRows);
  const total = data.reduce((a, r) => a + Number(r.amount), 0);
  if (total === 0) return <p className="empty">Belum ada data.</p>;
  const max = Math.max(...data.map((r) => Number(r.amount)));
  return (
    <div className="bars">
      {data.map((r, i) => (
        <div className="bar-row" key={i}>
          <span className="bar-name">{r.name || "Tanpa kategori"}</span>
          <span className="bar-track">
            <span className="bar-fill" style={{ width: `${Math.max(3, (Number(r.amount) / max) * 100)}%`, background: PALETTE[i % PALETTE.length] }} />
          </span>
          <span className="bar-val">{short(Number(r.amount))}</span>
        </div>
      ))}
    </div>
  );
}

/** Donut proporsi; rows = {name, amount}. */
export function Donut({ rows, size = 138 }: { rows: { name: string | null; amount: string | number }[]; size?: number }) {
  const data = rows.filter((r) => Number(r.amount) > 0);
  const total = data.reduce((a, r) => a + Number(r.amount), 0);
  if (total === 0) return <p className="empty">Belum ada data.</p>;
  const r = 40, c = 2 * Math.PI * r;
  let acc = 0;
  return (
    <div className="ring-wrap">
      <div className="donut-box" style={{ width: size, height: size }}>
        <svg viewBox="0 0 100 100" role="img" aria-label="Proporsi pengeluaran">
          <circle cx="50" cy="50" r={r} fill="none" stroke="currentColor" strokeOpacity=".09" strokeWidth="14" />
          {data.slice(0, 8).map((s, i) => {
            const frac = Number(s.amount) / total;
            const el = (
              <circle
                key={i} cx="50" cy="50" r={r} fill="none"
                stroke={PALETTE[i % PALETTE.length]} strokeWidth="14" strokeLinecap="butt"
                strokeDasharray={`${frac * c} ${c}`} strokeDashoffset={-acc * c}
                transform="rotate(-90 50 50)" className="seg" style={{ animationDelay: `${i * 60}ms` }}
              />
            );
            acc += frac;
            return el;
          })}
        </svg>
        <div className="donut-mid">
          <small>total</small>
          <b>{short(total)}</b>
        </div>
      </div>
      <div className="donut-legend">
        {data.slice(0, 6).map((s, i) => (
          <div className="r" key={i}>
            <span className="dot" style={{ background: PALETTE[i % PALETTE.length] }} />
            <span className="ell">{s.name || "Tanpa kategori"}</span>
            <span className="push muted">{Math.round((Number(s.amount) / total) * 100)}%</span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Cincin progres target tabungan. */
export function Ring({ percent, size = 52, label }: { percent: number; size?: number; label?: string }) {
  const p = Math.max(0, Math.min(100, percent));
  const r = 20, c = 2 * Math.PI * r;
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" role="img" aria-label={`progres ${Math.round(p)}%`}>
      <circle cx="24" cy="24" r={r} fill="none" stroke="currentColor" strokeOpacity=".14" strokeWidth="5" />
      <circle cx="24" cy="24" r={r} fill="none" stroke="var(--brand)" strokeWidth="5"
        strokeLinecap="round" strokeDasharray={`${(p / 100) * c} ${c}`}
        transform="rotate(-90 24 24)" className="seg" />
      <text x="24" y="27" textAnchor="middle" fontSize="10" fontWeight="700" fill="currentColor">{Math.round(p)}{label ?? "%"}</text>
    </svg>
  );
}

/** Sparkline mini untuk kartu statistik. */
export function Spark({ values, tone = "var(--brand)" }: { values: number[]; tone?: string }) {
  if (values.length < 2) return null;
  const max = Math.max(...values), min = Math.min(...values);
  const span = max - min || 1;
  const pts: Pt[] = values.map((v, i) => [(i / (values.length - 1)) * 100, 26 - ((v - min) / span) * 22]);
  return (
    <svg className="spark" viewBox="0 0 100 28" preserveAspectRatio="none" aria-hidden="true">
      <path d={smooth(pts)} fill="none" stroke={tone} strokeWidth="2" strokeLinecap="round" className="draw-fast" />
    </svg>
  );
}
