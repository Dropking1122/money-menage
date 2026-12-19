"use client";

import { useEffect, useRef } from "react";
import { Close } from "./Icons";

/** Popup/modal seragam: bottom-sheet di ponsel, dialog tengah di desktop. */
export function Modal({
  open,
  title,
  subtitle,
  onClose,
  children,
}: {
  open: boolean;
  title: string;
  subtitle?: string;
  onClose: () => void;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const layerRef = useRef<HTMLDivElement>(null);
  // simpan onClose di ref supaya effect tidak jalan ulang tiap ketikan (fokus tidak loncat)
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    if (!open) return;
    const prevFocus = document.activeElement as HTMLElement | null;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        closeRef.current();
        return;
      }
      if (e.key !== "Tab" || !ref.current) return;
      const nodes = ref.current.querySelectorAll<HTMLElement>(
        'a[href], button:not([disabled]), input:not([type=hidden]):not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
      );
      if (!nodes.length) return;
      const first = nodes[0];
      const last = nodes[nodes.length - 1];
      const active = document.activeElement;
      if (e.shiftKey && (active === first || !ref.current.contains(active))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && (active === last || !ref.current.contains(active))) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    // ikuti visual viewport supaya sheet tetap di atas keyboard (iOS/Android)
    const vv = window.visualViewport;
    const syncViewport = () => {
      const layer = layerRef.current;
      if (!layer || !vv) return;
      layer.style.height = vv.height + "px";
      layer.style.top = vv.offsetTop + "px";
    };
    syncViewport();
    vv?.addEventListener("resize", syncViewport);
    vv?.addEventListener("scroll", syncViewport);
    // saat field fokus, gulir ke tengah area yang terlihat
    const onFocusIn = (e: FocusEvent) => {
      const el = e.target as HTMLElement | null;
      if (!el || !ref.current?.contains(el)) return;
      if (!el.matches("input, select, textarea")) return;
      setTimeout(() => el.scrollIntoView({ block: "center", behavior: "smooth" }), 180);
    };
    ref.current?.addEventListener("focusin", onFocusIn);
    const t = setTimeout(() => {
      const modal = ref.current;
      if (!modal) return;
      // hanya autofocus di desktop; di layar sentuh biarkan pengguna memilih field
      if (window.matchMedia("(pointer: coarse)").matches) return;
      const el = modal.querySelector<HTMLElement>(
        "input:not([type=hidden]):not([type=date]), select, textarea"
      );
      el?.focus({ preventScroll: true });
    }, 120);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.body.style.overflow = prev;
      vv?.removeEventListener("resize", syncViewport);
      vv?.removeEventListener("scroll", syncViewport);
      ref.current?.removeEventListener("focusin", onFocusIn);
      clearTimeout(t);
      prevFocus?.focus?.({ preventScroll: true });
    };
  }, [open]);
  if (!open) return null;
  return (
    <div className="modal-layer" ref={layerRef} style={{ position: "fixed" }}>
      <div className="modal-back" onClick={onClose} />
      <div className="modal" role="dialog" aria-modal="true" aria-label={title} ref={ref}>
        <div className="modal-head">
          <div>
            <h2>{title}</h2>
            {subtitle ? <p className="muted">{subtitle}</p> : null}
          </div>
          <button type="button" className="icon tiny" onClick={onClose} aria-label="Tutup">
            <Close />
          </button>
        </div>
        <div className="modal-body">{children}</div>
      </div>
    </div>
  );
}

/** Dialog konfirmasi pengganti window.confirm: judul, pesan, rincian, tombol jelas. */
export function Confirm({
  open,
  title,
  message,
  detail,
  confirmLabel = "Ya, lanjutkan",
  cancelLabel = "Batal",
  tone = "brand",
  busy = false,
  onConfirm,
  onCancel,
}: {
  open: boolean;
  title: string;
  message?: string;
  detail?: React.ReactNode;
  confirmLabel?: string;
  cancelLabel?: string;
  tone?: "brand" | "danger";
  busy?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onCancel();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open, busy, onCancel]);
  if (!open) return null;
  return (
    <div className="modal-layer">
      <div className="modal-back" onClick={() => !busy && onCancel()} />
      <div className="modal confirm" role="alertdialog" aria-modal="true" aria-label={title}>
        <div className={"confirm-icon " + tone} aria-hidden="true">
          {tone === "danger" ? "!" : "?"}
        </div>
        <h2 className="confirm-title">{title}</h2>
        {message ? <p className="confirm-msg">{message}</p> : null}
        {detail ? <div className="confirm-detail">{detail}</div> : null}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onCancel} disabled={busy}>
            {cancelLabel}
          </button>
          <button
            type="button"
            className={tone === "danger" ? "danger" : ""}
            onClick={onConfirm}
            disabled={busy}
          >
            {busy ? "Memproses…" : confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Tombol pembuka popup tambah. */
export function AddButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" className="add-btn" onClick={onClick} aria-label={label}>
      <span aria-hidden="true">+</span> {label}
    </button>
  );
}
