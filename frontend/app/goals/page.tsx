"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Confirm, Modal } from "@/components/Modal";
import { api, money } from "@/lib/api";

type Goal = {
  id: string; name: string; description: string | null; target_amount: string; target_date: string | null;
  owner_member_id: string | null; owner_name: string | null; goal_type: string; status: string; allocated: string;
};
type Wallet = { id: string; name: string };
type Member = { id: string; name: string };
type Alloc = { id: string; wallet_id: string; wallet_name: string; amount: string; status: string };

export default function GoalsPage() {
  const { data, err, reload } = useLoad<Goal[]>(() => api("/goals"));
  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: members } = useLoad<Member[]>(() => api("/members"));
  const [form, setForm] = useState({ name: "", target_amount: "", target_date: "", owner_member_id: "", description: "" });
  const [alloc, setAlloc] = useState({ goal_id: "", wallet_id: "", amount: "" });
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");
  const [allocs, setAllocs] = useState<Record<string, Alloc[]>>({});
  const [editId, setEditId] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const [releaseTarget, setReleaseTarget] = useState<{ goal: Goal; id: string } | null>(null);
  const [closeTarget, setCloseTarget] = useState<Goal | null>(null);

  const toggleAllocs = async (id: string) => {
    if (allocs[id]) return setAllocs((a) => { const n = { ...a }; delete n[id]; return n; });
    try {
      const r = await api<{ allocations: Alloc[] }>(`/goals/${id}/progress`);
      setAllocs((a) => ({ ...a, [id]: r.allocations }));
    } catch (e: any) { setFerr(e.message); }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFerr("");
    setMsg("");
    try {
      const json = {
        name: form.name,
        target_amount: form.target_amount,
        target_date: form.target_date || null,
        owner_member_id: form.owner_member_id || null,
        description: form.description || null,
      };
      if (editId) {
        await api(`/goals/${editId}`, { method: "PUT", json });
        setMsg("Target tabungan diperbarui.");
      } else {
        await api("/goals", { json });
        setMsg("Target tabungan dibuat.");
      }
      setEditId(null);
      setFormOpen(false);
      setForm({ name: "", target_amount: "", target_date: "", owner_member_id: "", description: "" });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const openAdd = () => {
    setEditId(null);
    setFerr("");
    setMsg("");
    setForm({ name: "", target_amount: "", target_date: "", owner_member_id: "", description: "" });
    setFormOpen(true);
  };

  const startEdit = (g: Goal) => {
    setFormOpen(true);
    setEditId(g.id);
    setFerr("");
    setMsg("");
    setForm({
      name: g.name,
      target_amount: g.target_amount,
      target_date: g.target_date || "",
      owner_member_id: g.owner_member_id || "",
      description: g.description || "",
    });
  };

  const allocate = async () => {
    setMsg("");
    setFerr("");
    try {
      await api(`/goals/${alloc.goal_id}/allocate`, {
        json: { wallet_id: alloc.wallet_id, amount: alloc.amount },
      });
      setMsg("Dana dialokasikan ke target.");
      setAlloc({ ...alloc, amount: "" });
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const release = (g: Goal, id: string) => setReleaseTarget({ goal: g, id });
  const doRelease = async () => {
    if (!releaseTarget) return;
    try {
      await api(`/goals/${releaseTarget.goal.id}/allocations/${releaseTarget.id}/release`, { method: "POST" });
      setReleaseTarget(null);
      setMsg("Alokasi dikeluarkan; dana kembali tersedia di dompet.");
      reload();
    } catch (e: any) {
      setReleaseTarget(null);
      setFerr(e.message);
    }
  };

  const close = (g: Goal) => setCloseTarget(g);
  const doClose = async () => {
    if (!closeTarget) return;
    try {
      await api(`/goals/${closeTarget.id}`, {
        method: "PUT",
        json: {
          name: closeTarget.name,
          description: closeTarget.description,
          target_amount: closeTarget.target_amount,
          target_date: closeTarget.target_date,
          owner_member_id: null,
          goal_type: closeTarget.goal_type,
          status: "achieved",
        },
      });
      setCloseTarget(null);
      setMsg(`Target "${closeTarget.name}" ditandai selesai.`);
      reload();
    } catch (e: any) {
      setCloseTarget(null);
      setFerr(e.message);
    }
  };

  const pct = (a: string, t: string) => {
    const ta = Number(t);
    return ta > 0 ? Math.min(100, Math.round((Number(a) / ta) * 100)) : 0;
  };

  return (
    <Shell title="Tabungan & Target" subtitle="Alokasikan dana dari dompet ke target; alokasi tidak dihitung sebagai pengeluaran.">
      {err ? <p className="err">{err}</p> : null}
      <div className="row" style={{ marginBottom: 12 }}>
        <AddButton label="Target baru" onClick={openAdd} />
        {msg && !formOpen ? <span className="ok" style={{ margin: 0 }}>{msg}</span> : null}
        {ferr && !formOpen ? <span className="err" style={{ margin: 0 }}>{ferr}</span> : null}
      </div>

      <div className="grid c2">
        {(data ?? []).map((g) => (
          <div key={g.id} className="card">
            <div className="row">
              <h2 style={{ margin: 0 }}>{g.name}</h2>
              <span className={"tag " + (g.status === "active" ? "posted" : "expense")}>{g.status}</span>
            </div>
            <p className="muted" style={{ fontSize: 13, marginTop: 6 }}>
              {g.description || "Tanpa keterangan"}
              {g.owner_name ? ` · untuk ${g.owner_name}` : ""}
              {g.target_date ? ` · target ${g.target_date}` : ""}
            </p>
            <div className="bar" style={{ margin: "10px 0" }}>
              <span style={{ width: pct(g.allocated, g.target_amount) + "%" }} />
            </div>
            <div className="row">
              <span>{money(g.allocated)} teralokasi</span>
              <span className="push">{pct(g.allocated, g.target_amount)}% dari {money(g.target_amount)}</span>
            </div>
            <div className="row" style={{ marginTop: 10 }}>
              <select value={alloc.goal_id} onChange={(e) => setAlloc({ ...alloc, goal_id: e.target.value })} style={{ maxWidth: 150 }}>
                {(data ?? []).map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
              </select>
              <select value={alloc.wallet_id} onChange={(e) => setAlloc({ ...alloc, wallet_id: e.target.value })} style={{ maxWidth: 150 }}>
                <option value="">Dompet…</option>
                {(wallets ?? []).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
              </select>
              <input value={alloc.amount} onChange={(e) => setAlloc({ ...alloc, amount: e.target.value })} placeholder="Jumlah" inputMode="decimal" style={{ maxWidth: 110 }} />
              <button className="small" disabled={!alloc.goal_id || !alloc.wallet_id || !alloc.amount} onClick={allocate}>Alokasi</button>
            </div>
            {Number(g.allocated) > 0 || allocs[g.id] ? (
              <div style={{ marginTop: 10 }}>
                <button className="ghost small" onClick={() => toggleAllocs(g.id)}>
                  {allocs[g.id] ? "Tutup alokasi" : "Lihat alokasi"}
                </button>
                {(allocs[g.id] ?? []).map((a) => (
                  <div key={a.id} className="row" style={{ marginTop: 6 }}>
                    <span className="muted" style={{ fontSize: 13 }}>{a.wallet_name} · {money(a.amount)} · {a.status}</span>
                    {a.status === "active" ? <button className="ghost small push" onClick={() => release(g, a.id)}>Rilis</button> : null}
                  </div>
                ))}
              </div>
            ) : null}
            <div className="row" style={{ marginTop: 10 }}>
              <button className="ghost small" onClick={() => startEdit(g)}>Ubah target</button>
              {g.status === "active" ? (
                <button className="ghost small" onClick={() => close(g)}>Tandai selesai</button>
              ) : null}
            </div>
          </div>
        ))}
        {(data ?? []).length === 0 ? <p className="muted">Belum ada target.</p> : null}
      </div>

      <Modal open={formOpen} onClose={() => { setFormOpen(false); setEditId(null); }} title={editId ? "Ubah target" : "Target baru"}>
      <form onSubmit={submit}>
        <div className="form">
          <div>
            <label>Nama</label>
            <input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label>Jumlah target</label>
            <input value={form.target_amount} onChange={(e) => setForm({ ...form, target_amount: e.target.value })} inputMode="decimal" required />
          </div>
          <div>
            <label>Tanggal target</label>
            <input type="date" value={form.target_date} onChange={(e) => setForm({ ...form, target_date: e.target.value })} />
          </div>
          <div>
            <label>Pemilik</label>
            <select value={form.owner_member_id} onChange={(e) => setForm({ ...form, owner_member_id: e.target.value })}>
              <option value="">— umum —</option>
              {(members ?? []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
          </div>
          <div className="wide">
            <label>Keterangan</label>
            <input value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          </div>
          <div className="row">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? (
              <button type="button" className="ghost" onClick={() => { setEditId(null); setFormOpen(false); setForm({ name: "", target_amount: "", target_date: "", owner_member_id: "", description: "" }); }}>Batal</button>
            ) : null}
          </div>
        </div>
        {ferr ? <p className="err">{ferr}</p> : null}
      </form>
      </Modal>
      <Confirm
        open={!!releaseTarget}
        tone="danger"
        title="Keluarkan alokasi ini?"
        message={releaseTarget ? `Dana akan dikembalikan ke dompet dan tidak lagi terhitung di target "${releaseTarget.goal.name}".` : ""}
        confirmLabel="Ya, keluarkan"
        onConfirm={doRelease}
        onCancel={() => setReleaseTarget(null)}
      />
      <Confirm
        open={!!closeTarget}
        title="Tandai target selesai?"
        message={closeTarget ? `"${closeTarget.name}" akan ditandai tercapai.` : ""}
        detail={closeTarget ? <div className="row"><span>Terlumpul</span><b>{money(closeTarget.allocated)}</b></div> : null}
        confirmLabel="Ya, tandai selesai"
        onConfirm={doClose}
        onCancel={() => setCloseTarget(null)}
      />
    </Shell>
  );
}
