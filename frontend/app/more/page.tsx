"use client";

import Link from "next/link";
import { Shell } from "@/components/Shell";
import { api } from "@/lib/api";

const ITEMS = [
  { href: "/goals/", label: "Tabungan & Target", desc: "Alokasi dana ke target, tanpa dihitung pengeluaran." },
  { href: "/bills/", label: "Tagihan", desc: "Jatuh tempo, status bayar, catat sebagai pengeluaran." },
  { href: "/recurring/", label: "Transaksi Rutin", desc: "Pemasukan/pengeluaran berulang yang diposting otomatis." },
  { href: "/members/", label: "Anggota", desc: "Profil anggota keluarga, bukan akun login." },
  { href: "/reports/", label: "Laporan", desc: "Arus kas, komposisi pengeluaran, saldo dompet." },
  { href: "/settings/", label: "Pengaturan", desc: "Keluarga, kategori, export, backup, password." },
];

export default function MorePage() {
  // Tombol Keluar desktop ada di sidebar; di mobile sidebar disembunyikan, jadi tombol ini yang dipakai.
  const logout = async () => {
    await api("/auth/logout", { method: "POST" }).catch(() => {});
    location.href = "/login/";
  };

  return (
    <Shell title="Lainnya" subtitle="Menu lain.">
      <div className="grid c2">
        {ITEMS.map((i) => (
          <Link key={i.href} href={i.href} className="card">
            <h2 style={{ marginTop: 0 }}>{i.label}</h2>
            <p className="muted" style={{ margin: 0, fontSize: 13 }}>{i.desc}</p>
          </Link>
        ))}
      </div>

      <button className="ghost only-mobile" style={{ marginTop: 14, width: "100%", justifyContent: "center" }} onClick={logout}>
        Keluar dari akun
      </button>
    </Shell>
  );
}
