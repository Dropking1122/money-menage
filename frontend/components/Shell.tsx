"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import { Pwa } from "./Pwa";
import { Chart, Home, Moon, Plus, Receipt, Settings, Sun, Target, Wallet } from "./Icons";

const NAV = [
  { href: "/", label: "Ringkasan", Icon: Home },
  { href: "/transactions/", label: "Transaksi", Icon: Receipt },
  { href: "/wallets/", label: "Dompet", Icon: Wallet },
  { href: "/goals/", label: "Tabungan", Icon: Target },
  { href: "/bills/", label: "Tagihan", Icon: Receipt },
  { href: "/recurring/", label: "Rutin", Icon: Receipt },
  { href: "/members/", label: "Anggota", Icon: Target },
  { href: "/reports/", label: "Laporan", Icon: Chart },
  { href: "/settings/", label: "Pengaturan", Icon: Settings },
];

// 4 tab + slot FAB di tengah; sisanya di halaman Lainnya.
const TABS = [NAV[0], NAV[1], null, NAV[3], NAV[4]] as const;

export type Theme = "light" | "dark";

export function applyTheme(t: Theme) {
  document.documentElement.dataset.theme = t;
  try {
    localStorage.setItem("theme", t);
  } catch {}
}

export function ThemeToggle({ className = "" }: { className?: string }) {
  const [theme, setTheme] = useState<Theme>("light");
  useEffect(() => {
    const cur = (document.documentElement.dataset.theme as Theme) || "light";
    setTheme(cur);
  }, []);
  const flip = () => {
    const next: Theme = theme === "dark" ? "light" : "dark";
    setTheme(next);
    applyTheme(next);
  };
  return (
    <button className={"icon " + className} onClick={flip} aria-label={theme === "dark" ? "Mode terang" : "Mode gelap"} title="Ganti tema">
      {theme === "dark" ? <Sun /> : <Moon />}
    </button>
  );
}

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
            <n.Icon />
            {n.label}
          </Link>
        ))}
        <div className="spacer" />
        <div className="who">{email}</div>
        <div className="row">
          <ThemeToggle />
          <button className="ghost small" onClick={logout}>Keluar</button>
        </div>
      </aside>

      <main className="main">
        <div className="appbar">
          <div className="title">
            {title}
            {subtitle ? <small>{subtitle}</small> : null}
          </div>
          <div className="acts">
            <ThemeToggle />
          </div>
        </div>

        <div className="head">
          <div>
            <h1>{title}</h1>
            {subtitle ? <p>{subtitle}</p> : null}
          </div>
          <div className="actions">
            <Link href="/add/" className="btn small">
              <Plus /> Transaksi
            </Link>
          </div>
        </div>
        {children}
      </main>

      <Link href="/add/" className="fab" aria-label="Tambah transaksi">
        <Plus />
      </Link>

      <Pwa />

      <nav className="mobile-nav">
        {TABS.map((n, i) =>
          n === null ? (
            <span key={"slot" + i} className="slot" />
          ) : (
            <Link key={n.href} href={n.href} className={on(n.href) ? "on" : ""}>
              <n.Icon />
              {n.label}
            </Link>
          )
        )}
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
