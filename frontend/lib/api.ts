const BASE = process.env.NEXT_PUBLIC_API_BASE || "/api";

export function csrf(): string {
  if (typeof document === "undefined") return "";
  const m = document.cookie.match(/(?:^|;\s*)csrf=([^;]+)/);
  return m ? decodeURIComponent(m[1]) : "";
}

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

export async function api<T = any>(path: string, opts: RequestInit & { json?: any } = {}): Promise<T> {
  const headers: Record<string, string> = { ...(opts.headers as any) };
  const method = (opts.method || (opts.json !== undefined ? "POST" : "GET")).toUpperCase();
  if (opts.json !== undefined) {
    headers["content-type"] = "application/json";
  }
  if (method !== "GET" && method !== "HEAD") headers["x-csrf-token"] = csrf();

  const res = await fetch(BASE + path, {
    ...opts,
    method,
    headers,
    body: opts.json !== undefined ? JSON.stringify(opts.json) : opts.body,
    credentials: "include",
  });

  if (res.status === 401) {
    if (typeof window !== "undefined" && !location.pathname.startsWith("/login")) {
      location.href = "/login/";
    }
    throw new ApiError(401, "unauthorized");
  }
  const ct = res.headers.get("content-type") || "";
  const data = ct.includes("json") ? await res.json().catch(() => null) : await res.text();
  if (!res.ok) {
    const msg = (data && (data.error || data.message)) || `HTTP ${res.status}`;
    throw new ApiError(res.status, typeof msg === "string" ? msg : JSON.stringify(msg));
  }
  return data as T;
}

export const money = (v: string | number | null | undefined) => {
  const n = Number(v ?? 0);
  return n.toLocaleString("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 2 });
};

export const today = () => new Date().toISOString().slice(0, 10);
