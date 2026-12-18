"use client";

import { useEffect, useState } from "react";

/** Tombol pasang PWA + pemberitahuan versi baru. Tanpa state global. */
export function Pwa() {
  const [prompt, setPrompt] = useState<any>(null);
  const [hidden, setHidden] = useState(false);
  const [waiting, setWaiting] = useState<ServiceWorker | null>(null);
  const [iosHint, setIosHint] = useState(false);

  useEffect(() => {
    const onPrompt = (e: Event) => {
      e.preventDefault();
      setPrompt(e);
    };
    window.addEventListener("beforeinstallprompt", onPrompt);

    const ios = /iphone|ipad|ipod/i.test(navigator.userAgent) && !(navigator as any).standalone;
    if (ios) setIosHint(localStorage.getItem("ios-hint-dismissed") !== "1");

    const onUpdate = (e: Event) => setWaiting((e as CustomEvent).detail?.waiting ?? null);
    window.addEventListener("sw-update", onUpdate);

    // logo diganti/dihapus: segarkan favicon, apple-touch-icon, dan manifest PWA
    const onLogo = () => {
      const v = Date.now();
      document
        .querySelectorAll('link[rel="icon"], link[rel="apple-touch-icon"]')
        .forEach((l) => {
          const href = l.getAttribute("href") || "";
          if (href.startsWith("/api/icons/")) l.setAttribute("href", href.split("?")[0] + "?v=" + v);
        });
      document
        .querySelector('link[rel="manifest"]')
        ?.setAttribute("href", "/api/manifest.webmanifest?v=" + v);
    };
    window.addEventListener("logo-changed", onLogo);
    navigator.serviceWorker?.getRegistration().then((r) => r?.waiting && setWaiting(r.waiting)).catch(() => {});
    return () => {
      window.removeEventListener("beforeinstallprompt", onPrompt);
      window.removeEventListener("sw-update", onUpdate);
      window.removeEventListener("logo-changed", onLogo);
    };
  }, []);

  const install = async () => {
    if (!prompt) return;
    prompt.prompt();
    await prompt.userChoice.catch(() => {});
    setPrompt(null);
  };

  const reload = () => {
    waiting?.postMessage("SKIP_WAITING");
    setTimeout(() => location.reload(), 250);
  };

  if (waiting) {
    return (
      <div className="toast">
        <span>Versi baru tersedia.</span>
        <button className="small" onClick={reload}>Muat ulang</button>
        <button className="ghost small" onClick={() => setWaiting(null)}>Nanti</button>
      </div>
    );
  }

  if (prompt && !hidden) {
    return (
      <div className="toast">
        <span>Pasang Menage di layar utama.</span>
        <button className="small" onClick={install}>Pasang</button>
        <button className="ghost small" onClick={() => setHidden(true)}>Tutup</button>
      </div>
    );
  }

  if (iosHint) {
    return (
      <div className="toast">
        <span>iOS: Bagikan → Tambah ke Layar Utama.</span>
        <button
          className="ghost small"
          onClick={() => {
            localStorage.setItem("ios-hint-dismissed", "1");
            setIosHint(false);
          }}
        >
          Mengerti
        </button>
      </div>
    );
  }

  return null;
}
