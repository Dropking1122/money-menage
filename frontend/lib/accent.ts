export const ACCENTS = [
  { name: "Teal", hex: "#0f766e" },
  { name: "Biru", hex: "#2563eb" },
  { name: "Indigo", hex: "#4f46e5" },
  { name: "Ungu", hex: "#7c3aed" },
  { name: "Pink", hex: "#db2777" },
  { name: "Merah", hex: "#dc2626" },
  { name: "Oranye", hex: "#ea580c" },
  { name: "Hijau", hex: "#16a34a" },
  { name: "Cokelat", hex: "#92400e" },
];

const isHex = (v: string | null): v is string => !!v && /^#[0-9a-fA-F]{6}$/.test(v);

const luminance = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = c.map((x) => (x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

export function readAccent(): string | null {
  try {
    const v = localStorage.getItem("accent");
    return isHex(v) ? v : null;
  } catch {
    return null;
  }
}

export function applyAccent(hex: string | null) {
  const el = document.documentElement;
  if (!isHex(hex)) {
    el.removeAttribute("data-accent");
    el.style.removeProperty("--accent");
    el.style.removeProperty("--accent-ink");
    try { localStorage.removeItem("accent"); } catch {}
    return;
  }
  el.dataset.accent = "1";
  el.style.setProperty("--accent", hex);
  el.style.setProperty("--accent-ink", luminance(hex) > 0.62 ? "#101828" : "#ffffff");
  try { localStorage.setItem("accent", hex); } catch {}
}
