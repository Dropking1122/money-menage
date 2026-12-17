"use client";

import Link from "next/link";
import { Shell } from "@/components/Shell";
import { api } from "@/lib/api";
import { Chart, Chevron, Info, Receipt, Repeat, Settings, Target, Users } from "@/components/Icons";

const ITEMS = [
  { href: "/goals/", label: "Tabungan & Target", desc: "Alokasi dana ke target, tanpa dihitung pengeluaran.", Icon: Target },
  { href: "/bills/", label: "Tagihan", desc: "Jatuh tempo, status bayar, catat sebagai pengeluaran.", Icon: Receipt },
  { href: "/recurring/", label: "Transaksi Rutin", desc: "Pemasukan/pengeluaran berulang yang diposting otomatis.", Icon: Repeat },
  { href: "/members/", label: "Anggota", desc: "Profil anggota keluarga, bukan akun login.", Icon: Users },
  { href: "/reports/", label: "Laporan", desc: "Arus kas, komposisi pengeluaran, saldo dompet.", Icon: Chart },
  { href: "/settings/", label: "Pengaturan", desc: "Keluarga, logo, kategori, export, backup, password.", Icon: Settings },
  { href: "/about/", label: "Tentang aplikasi", desc: "Info aplikasi dan pengembang RevdStore.", Icon: Info },
];

export default function MorePage() {
  // Tombol Keluar desktop ada di sidebar; di mobile sidebar disembunyikan, jadi tombol ini yang dipakai.
  const logout = async () => {
    await api("/auth/logout", { method: "POST" }).catch(() => {});
    location.href = "/login/";
  };

  return (
    <Shell title="Lainnya" subtitle="Menu lain.">
      <div className="more-grid">
        {ITEMS.map((i, n) => (
          <Link key={i.href} href={i.href} className="card more-card stagger-item" style={{ ["--i" as any]: n }}>
            <span className="tile-ico"><i.Icon /></span>
            <span className="more-txt">
              <b>{i.label}</b>
              <small>{i.desc}</small>
            </span>
            <Chevron />
          </Link>
        ))}
      </div>

      <button className="ghost only-mobile" style={{ marginTop: 14, width: "100%", justifyContent: "center" }} onClick={logout}>
        Keluar dari akun
      </button>
    </Shell>
  );
}
