"use client";

import { useState } from "react";
import { api, ApiError } from "@/lib/api";

export default function LoginPage() {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [hint, setHint] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setErr("");
    try {
      await api("/auth/login", { json: { email, password } });
      setHint("");
      location.href = "/";
    } catch (e: any) {
      if (e instanceof ApiError && e.status === 404 && /no family/i.test(e.message)) {
        setHint("Password admin pertama hanya dicetak sekali saat instalasi. Lihat WORKLOG.md untuk cara reset via SQL.");
      }
      setErr("Email atau password salah.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="login">
      <form className="card" onSubmit={submit}>
        <div className="brand">
          <img className="brand-logo" src="/api/logo" alt="" onError={(e) => (e.currentTarget.style.display = "none")} />
          MENAGE
        </div>
        <p className="hint">Keuangan keluarga — masuk untuk melanjutkan</p>
        <div className="field">
          <label>Alamat email</label>
          <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required autoComplete="username" />
        </div>
        <div className="field">
          <label>Password</label>
          <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required autoComplete="current-password" />
        </div>
        {err ? <p className="err">{err}</p> : null}
        {hint ? <p className="muted" style={{ fontSize: 12 }}>{hint}</p> : null}
        <button disabled={busy}>{busy ? "Memproses…" : "Masuk"}</button>
      </form>
    </div>
  );
}
