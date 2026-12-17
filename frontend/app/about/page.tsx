"use client";

import { useEffect, useState } from "react";
import { Shell } from "@/components/Shell";
import { ArrowRight, Chart, Check, Download, Receipt, Repeat, Settings, Swap, Target, Users, Wallet } from "@/components/Icons";

const FITUR = [
  { Icon: Wallet, title: "Dompet & saldo", desc: "Kas, rekening, dan dompet digital; saldo dihitung dari ledger, bukan diketik manual." },
  { Icon: Swap, title: "Transaksi", desc: "Pemasukan, pengeluaran, transfer, dan penyesuaian. Yang sudah diposting bisa dikoreksi lewat reversal." },
  { Icon: Receipt, title: "Tagihan", desc: "Tagihan sekali bayar atau tiap bulan; setelah dibayar, bulan depan dibuat otomatis." },
  { Icon: Repeat, title: "Transaksi rutin", desc: "Pemasukan/pengeluaran berulang yang diposting otomatis oleh server." },
  { Icon: Target, title: "Tabungan & target", desc: "Alokasi dana dari dompet ke target tanpa dihitung sebagai pengeluaran." },
  { Icon: Users, title: "Anggota keluarga", desc: "Profil anggota untuk atribusi transaksi — bukan akun login terpisah." },
  { Icon: Chart, title: "Laporan", desc: "Arus kas, komposisi pengeluaran, saldo dompet, dan neraca saldo." },
  { Icon: Settings, title: "Pengaturan & cadangan", desc: "Logo, kategori, export data, backup, dan pemulihan." },
];

export default function AboutPage() {
  const [hasLogo, setHasLogo] = useState(true);

  useEffect(() => {
    const onLogo = () => setHasLogo(true);
    window.addEventListener("logo-changed", onLogo);
    return () => window.removeEventListener("logo-changed", onLogo);
  }, []);

  return (
    <Shell title="Tentang" subtitle="Info aplikasi dan pengembang.">
      <div className="card about-hero">
        <div className="about-brand">
          <span className="brand-mark lg">
            {hasLogo ? <img src="/api/logo" alt="" onError={() => setHasLogo(false)} /> : "M"}
          </span>
          <div>
            <h1 style={{ margin: 0, fontSize: 22 }}>Menage</h1>
            <p className="muted" style={{ margin: "2px 0 0", fontSize: 13.5 }}>
              Pencatatan keuangan keluarga — satu admin, anggota sebagai profil.
            </p>
          </div>
        </div>
        <p style={{ margin: "12px 0 0", fontSize: 14, lineHeight: 1.55 }}>
          Semua uang dicatat dengan pembukuan berpasangan (double-entry): setiap transaksi masuk sebagai entri debit dan kredit,
          sehingga total selalu seimbang. Transaksi yang sudah diposting tidak dihapus — kesalahan dikoreksi dengan reversal,
          dan jejak auditnya tetap tersimpan.
        </p>
      </div>

      <h2 style={{ margin: "18px 0 8px" }}>Yang bisa dilakukan</h2>
      <div className="about-grid">
        {FITUR.map((f, i) => (
          <div key={f.title} className="card about-card stagger-item" style={{ ["--i" as any]: i }}>
            <span className="tile-ico"><f.Icon /></span>
            <b>{f.title}</b>
            <small>{f.desc}</small>
          </div>
        ))}
      </div>

      <div className="grid c2" style={{ marginTop: 14 }}>
        <div className="card">
          <h2>Keamanan & privasi</h2>
          <ul className="about-list">
            <li><Check /> Satu akun admin dengan password ter-hash Argon2id.</li>
            <li><Check /> Sesi lewat cookie HttpOnly + token CSRF pada setiap perubahan data.</li>
            <li><Check /> Backup tidak pernah memuat password, token, atau secret.</li>
            <li><Check /> Data tersimpan di server sendiri; tidak ada pihak ketiga yang menerima data keuangan.</li>
          </ul>
        </div>

        <div className="card">
          <h2>Pengembang</h2>
          <p style={{ marginTop: 0, fontSize: 14 }}>
            Aplikasi ini dikembangkan dan dirawat oleh <b>RevdStore</b>.
          </p>
          <a className="about-link" href="https://revaldi.cv" target="_blank" rel="noopener noreferrer">
            <span className="tile-ico"><Download /></span>
            <span>
              <b>revaldi.cv</b>
              <small>revaldi.cv — situs resmi RevdStore</small>
            </span>
            <ArrowRight />
          </a>
          <p className="muted" style={{ fontSize: 12.5, margin: "10px 0 0" }}>
            Aplikasi berjalan di <b>app.revaldi.cv</b> dan bisa dipasang sebagai aplikasi (PWA) di layar utama ponsel maupun desktop.
          </p>
        </div>
      </div>

      <p className="muted" style={{ textAlign: "center", fontSize: 12.5, margin: "18px 0 4px" }}>
        Menage · dikembangkan oleh RevdStore · revaldi.cv
      </p>
    </Shell>
  );
}
