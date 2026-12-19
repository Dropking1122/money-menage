"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { api, setCurrency } from "@/lib/api";
import { Pwa } from "./Pwa";
import { BellMenu } from "./Bell";
import { Chart, Grid, Home, Info, Moon, Plus, Receipt, Repeat, Settings, Sun, Swap, Target, Users, Wallet } from "./Icons";

const NAV = [
  { href: "/", label: "Ringkasan", Icon: Home },
  { href: "/transactions/", label: "Transaksi", Icon: Swap },
  { href: "/wallets/", label: "Dompet", Icon: Wallet },
  { href: "/goals/", label: "Tabungan", Icon: Target },
  { href: "/bills/", label: "Tagihan", Icon: Receipt },
  { href: "/recurring/", label: "Rutin", Icon: Repeat },
  { href: "/members/", label: "Anggota", Icon: Users },
  { href: "/reports/", label: "Laporan", Icon: Chart },
  { href: "/settings/", label: "Pengaturan", Icon: Settings },
  { href: "/about/", label: "Tentang", Icon: Info },
];

// 5 tab penuh, tanpa slot kosong. FAB mengambang di atas nav.
const TABS = [NAV[0], NAV[1], NAV[2], NAV[7], { href: "/more/", label: "Lainnya", Icon: Grid }];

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
    setTheme((document.documentElement.dataset.theme as Theme) || "light");
  }, []);
  const btn = useRef<HTMLButtonElement>(null);
  const flip = () => {
    const next: Theme = theme === "dark" ? "light" : "dark";
    const apply = () => {
      setTheme(next);
      applyTheme(next);
    };
    const d: any = document;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!d.startViewTransition || reduce) return apply();
    // Morph lingkaran dari tombol tema: View Transitions API + clip-path di CSS (html.theme-vt).
    const r = btn.current?.getBoundingClientRect();
    if (r) {
      document.documentElement.style.setProperty("--vt-x", r.left + r.width / 2 + "px");
      document.documentElement.style.setProperty("--vt-y", r.top + r.height / 2 + "px");
    }
    document.documentElement.classList.add("theme-vt");
    d.startViewTransition(apply).finished.finally(() => document.documentElement.classList.remove("theme-vt"));
  };
  return (
    <button ref={btn} className={"icon " + className} onClick={flip} aria-label={theme === "dark" ? "Mode terang" : "Mode gelap"} title="Ganti tema">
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
  // Logo bisa diganti di Pengaturan; /api/logo 404 kalau belum diatur -> jatuh ke huruf "M".
  const [hasLogo, setHasLogo] = useState(true);
  const [logoVer, setLogoVer] = useState(0);

  // Pengaturan memicu event ini setelah logo diganti/dihapus supaya sidebar ikut berubah tanpa reload.
  useEffect(() => {
    const onLogo = () => {
      setHasLogo(true);
      setLogoVer(Date.now());
    };
    window.addEventListener("logo-changed", onLogo);
    return () => window.removeEventListener("logo-changed", onLogo);
  }, []);

  useEffect(() => {
    // Perpanjang sesi di latar; abaikan bila gagal (mis. belum login).
    api("/auth/refresh", { method: "POST" }).catch(() => {});
    api<{ user: { email: string }; family?: { currency?: string } }>("/auth/me")
      .then((d) => {
        setEmail(d.user.email);
        setCurrency(d.family?.currency);
      })
      .catch(() => {});
  }, []);

  const on = (href: string) => (href === "/" ? path === "/" : path.startsWith(href));

  const logout = async () => {
    await api("/auth/logout", { method: "POST" }).catch(() => {});
    location.href = "/login/";
  };

  const initial = (email || "M").charAt(0).toUpperCase();

  return (
    <div className="app">
      <aside className="side">
        <div className="brand">
          <span className="brand-mark">
            {hasLogo ? (
              <img key={logoVer} src={`/api/logo?v=${logoVer}`} alt="" onError={() => setHasLogo(false)} />
            ) : (
              "M"
            )}
          </span>
          MENAGE
        </div>
        {NAV.map((n) => (
          <Link key={n.href} href={n.href} className={on(n.href) ? "on" : ""}>
            <n.Icon />
            {n.label}
          </Link>
        ))}
        <div className="spacer" />
        <div className="who">
          <span className="avatar sm">{initial}</span>
          {email}
        </div>
        <div className="row">
          <button className="ghost small" onClick={logout}>Keluar</button>
        </div>
      </aside>

      <main className="main">
        <header className="appbar">
          <div className="appbar-l">
            <span className="brand-mark appbar-logo">
              {hasLogo ? (
                <img key={logoVer} src={`/api/logo?v=${logoVer}`} alt="" onError={() => setHasLogo(false)} />
              ) : (
                "M"
              )}
            </span>
            <div className="title">
              {title}
              {subtitle ? <small>{subtitle}</small> : null}
            </div>
          </div>
          <div className="acts">
            <BellMenu />
            <ThemeToggle />
          </div>
        </header>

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

      <nav className="mobile-nav" aria-label="Navigasi utama">
        {TABS.map((n) => (
          <Link key={n.href} href={n.href} className={on(n.href) ? "on" : ""} aria-current={on(n.href) ? "page" : undefined}>
            <n.Icon />
            <span>{n.label}</span>
          </Link>
        ))}
      </nav>
    </div>
  );
}

export function useLoad<T>(fn: () => Promise<T>, deps: any[] = []) {
  const [data, setData] = useState<T | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const seq = useRef(0);
  const reload = () => {
    const id = ++seq.current;
    setBusy(true);
    fn()
      .then((d) => {
        if (id !== seq.current) return; // abaikan respons usang
        setData(d);
        setErr("");
      })
      .catch((e) => {
        if (id === seq.current) setErr(e.message || String(e));
      })
      .finally(() => {
        if (id === seq.current) setBusy(false);
      });
  };
  useEffect(() => {
    reload();
    return () => {
      seq.current++; // batalkan hasil permintaan sebelumnya
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return { data, err, busy, reload, setData };
}
