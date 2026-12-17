"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { api, money } from "@/lib/api";
import { Bell, Close, Receipt } from "./Icons";

type Bill = { id: string; name: string; amount: string; due_date: string; status: string };

const days = (d: string) => Math.ceil((new Date(d + "T00:00:00").getTime() - Date.now()) / 86400000);

export function dueLabel(d: string) {
  const n = days(d);
  if (n < 0) return `lewat ${Math.abs(n)} hari`;
  if (n === 0) return "hari ini";
  if (n === 1) return "besok";
  return `${n} hari lagi`;
}

/** Lonceng notifikasi: tagihan jatuh tempo / belum dibayar. */
export function BellMenu() {
  const [open, setOpen] = useState(false);
  const [bills, setBills] = useState<Bill[]>([]);

  useEffect(() => {
    api<{ upcoming_bills: Bill[] }>("/reports/overview")
      .then((d) => setBills((d.upcoming_bills ?? []).filter((b) => b.status === "unpaid")))
      .catch(() => setBills([]));
  }, [open]);

  const urgent = bills.filter((b) => days(b.due_date) <= 7);
  const total = urgent.reduce((a, b) => a + Number(b.amount), 0);

  return (
    <div className="bell-wrap">
      <button className={"icon bell" + (open ? " on" : "")} onClick={() => setOpen(!open)}
        aria-label="Notifikasi tagihan" aria-expanded={open}>
        <Bell />
        {urgent.length > 0 ? <span className="badge">{urgent.length}</span> : null}
      </button>

      {open ? (
        <>
          <div className="sheet-back" onClick={() => setOpen(false)} />
          <div className="bell-pop" role="dialog" aria-label="Notifikasi tagihan">
            <div className="bell-head">
              <b>Notifikasi</b>
              <span className="muted" style={{ fontSize: 12 }}>{urgent.length} perlu perhatian</span>
              <button className="icon tiny push" onClick={() => setOpen(false)} aria-label="Tutup"><Close /></button>
            </div>
            <div className="bell-body">
              {bills.length === 0 ? <p className="empty">Tidak ada tagihan belum dibayar.</p> : null}
              {bills.map((b) => {
                const late = days(b.due_date) < 0;
                const soon = !late && days(b.due_date) <= 3;
                return (
                  <Link key={b.id} href="/bills/" className="bell-item" onClick={() => setOpen(false)}>
                    <span className={"bell-dot " + (late ? "neg" : "")}><Receipt /></span>
                    <span className="bell-txt">
                      <b>{b.name}</b>
                      <small className={late ? "neg" : soon ? "warn-t" : "muted"}>
                        jatuh tempo {dueLabel(b.due_date)} · {b.due_date}
                      </small>
                    </span>
                    <span className="bell-amt">{money(b.amount)}</span>
                  </Link>
                );
              })}
            </div>
            {urgent.length > 0 ? (
              <div className="bell-foot">
                <span className="muted" style={{ fontSize: 12 }}>Total ≤7 hari</span>
                <b className="push">{money(total)}</b>
              </div>
            ) : null}
            <Link href="/bills/" className="btn small block" onClick={() => setOpen(false)} style={{ marginTop: 8 }}>
              Kelola tagihan
            </Link>
          </div>
        </>
      ) : null}
    </div>
  );
}
