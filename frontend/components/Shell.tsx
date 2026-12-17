"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { api } from "@/lib/api";

const NAV = [
  { href: "/", icon: "⌂", label: "Ringkasan" },
  { href: "/transactions/", icon: "⇄", label: "Transaksi" },
  { href: "/wallets/", icon: "▤", label: "Dompet" },
  { href: "/goals/", icon: "◎", label: "Tabungan" },
  { href: "/bills/", icon: "◫", label: "Tagihan" },
  { href: "/recurring/", icon: "↻", label: "Rutin" },
  { href: "/members/", icon: "☺", label: "Anggota" },
  { href: "/reports/", icon: "▦", label: "Laporan" },
  { href: "/settings/", icon: "⚙", label: "Pengaturan" },
];

export function Shell({
  title,
  subtitle,
  children,
}: {
  title: string;
  subtitle?: string;
  children: React.ReactNode;
}) {
  const path = usePathname();
  const [email, setEmail] = useState("");

  useEffect(() => {
    api<{ user: { email: string } }>("/auth/me")
      .then((d) => setEmail(d.user.email))
      .catch(() => {});
  }, []);

  const on = (href: string) => (href === "/" ? path === "/" : path.startsWith(href));

  const logout = async () => {
    await api("/auth/logout", { method: "POST" }).catch(() => {});
    location.href = "/login/";
  };

  return (
    <div className="app">
      <aside className="side">
        <div className="brand">MENAGE</div>
        {NAV.map((n) => (
          <Link key={n.href} href={n.href} className={on(n.href) ? "on" : ""}>
            {n.label}
          </Link>
        ))}
        <div className="spacer" />
        <div className="muted" style={{ fontSize: 12 }}>
          {email}
        </div>
        <button className="ghost small" onClick={logout}>
          Keluar
        </button>
      </aside>
      <main className="main">
        <div className="head">
          <div>
            <h1>{title}</h1>
            {subtitle ? <p>{subtitle}</p> : null}
          </div>
        </div>
        {children}
      </main>
      <nav className="mobile-nav">
        {NAV.slice(0, 4).map((n) => (
          <Link key={n.href} href={n.href} className={on(n.href) ? "on" : ""}>
            <span>{n.icon}</span>
            {n.label}
          </Link>
        ))}
        <Link href="/more/" className={path.startsWith("/more") ? "on" : ""}>
          <span>⋯</span>
          Lainnya
        </Link>
      </nav>
    </div>
  );
}

export function useLoad<T>(fn: () => Promise<T>, deps: any[] = []) {
  const [data, setData] = useState<T | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const reload = () => {
    setBusy(true);
    fn()
      .then((d) => {
        setData(d);
        setErr("");
      })
      .catch((e) => setErr(e.message || String(e)))
      .finally(() => setBusy(false));
  };
  useEffect(reload, deps);
  return { data, err, busy, reload, setData };
}
