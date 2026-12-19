"use client";

import { useState } from "react";
import { Shell, useLoad } from "@/components/Shell";
import { AddButton, Confirm, Modal } from "@/components/Modal";
import { Donut, short } from "@/components/Charts";
import { api, money } from "@/lib/api";

type Goal = {
  id: string; name: string; description: string | null; target_amount: string; target_date: string | null;
  owner_member_id: string | null; owner_name: string | null; goal_type: string; status: string; allocated: string;
};
type Wallet = { id: string; name: string; balance?: string };
type Member = { id: string; name: string };
type Alloc = { id: string; wallet_id: string; wallet_name: string; amount: string; status: string };

const emptyForm = { name: "", target_amount: "", target_date: "", owner_member_id: "", description: "" };

export default function GoalsPage() {
  const { data, err, reload } = useLoad<Goal[]>(() => api("/goals"));
  const { data: wallets } = useLoad<Wallet[]>(() => api("/wallets"));
  const { data: members } = useLoad<Member[]>(() => api("/members"));
  const [form, setForm] = useState(emptyForm);
  const [msg, setMsg] = useState("");
  const [ferr, setFerr] = useState("");
  const [editId, setEditId] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  // satu modal pengaturan per target: tidak ada state alokasi bersama antar-card
  const [sel, setSel] = useState<Goal | null>(null);
  const [alloc, setAlloc] = useState({ wallet_id: "", amount: "" });
  const [allocs, setAllocs] = useState<Alloc[]>([]);
  const [releaseTarget, setReleaseTarget] = useState<{ goal: Goal; id: string } | null>(null);
  const [closeTarget, setCloseTarget] = useState<Goal | null>(null);

  const loadAllocs = async (id: string) => {
    try {
      const r = await api<{ allocations: Alloc[] }>(`/goals/${id}/progress`);
      setAllocs(r.allocations ?? []);
    } catch (e: any) { setFerr(e.message); }
  };

  const openGoal = (g: Goal) => {
    setSel(g);
    setAlloc({ wallet_id: "", amount: "" });
    setAllocs([]);
    setFerr("");
    setMsg("");
    loadAllocs(g.id);
  };

  const refreshSelected = async (id: string) => {
    const fresh = await api<Goal[]>("/goals");
    reload();
    const g = fresh.find((x) => x.id === id) ?? null;
    setSel(g);
    if (g) await loadAllocs(id);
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
      setForm(emptyForm);
      reload();
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const openAdd = () => {
    setEditId(null);
    setFerr("");
    setMsg("");
    setForm(emptyForm);
    setFormOpen(true);
  };

  const startEdit = (g: Goal) => {
    setSel(null);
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
    if (!sel) return;
    setMsg("");
    setFerr("");
    try {
      await api(`/goals/${sel.id}/allocate`, {
        json: { wallet_id: alloc.wallet_id, amount: alloc.amount },
      });
      setAlloc({ wallet_id: "", amount: "" });
      setMsg("Dana dialokasikan ke target.");
      await refreshSelected(sel.id);
    } catch (e: any) {
      setFerr(e.message);
    }
  };

  const release = (g: Goal, id: string) => setReleaseTarget({ goal: g, id });
  const doRelease = async () => {
    if (!releaseTarget) return;
    const goalId = releaseTarget.goal.id;
    try {
      await api(`/goals/${goalId}/allocations/${releaseTarget.id}/release`, { method: "POST" });
      setReleaseTarget(null);
      setMsg("Alokasi dikeluarkan; dana kembali tersedia di dompet.");
      await refreshSelected(goalId);
    } catch (e: any) {
      setReleaseTarget(null);
      setFerr(e.message);
    }
  };

  const close = (g: Goal) => { setSel(null); setCloseTarget(g); };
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

  const goals = data ?? [];
  const active = goals.filter((g) => g.status === "active");
  const totalAllocated = active.reduce((a, g) => a + Number(g.allocated), 0);
  const totalTarget = active.reduce((a, g) => a + Number(g.target_amount), 0);

  return (
    <Shell title="Tabungan & Target" subtitle="Alokasikan dana dari dompet ke target: saldo dompet berkurang, total aset tetap, tidak dihitung sebagai pengeluaran.">
      {err ? <p className="err">{err}</p> : null}
      <div className="row" style={{ marginBottom: 12 }}>
        <AddButton label="Target baru" onClick={openAdd} />
        {msg && !formOpen && !sel ? <span className="ok" style={{ margin: 0 }}>{msg}</span> : null}
        {ferr && !formOpen && !sel ? <span className="err" style={{ margin: 0 }}>{ferr}</span> : null}
      </div>

      {goals.length > 0 ? (
        <div className="card" style={{ marginBottom: 14 }}>
          <div className="card-head"><h2>Alokasi per target</h2><span className="tag posted push">{short(totalAllocated)}</span></div>
          <Donut rows={goals.map((g) => ({ name: g.name, amount: g.allocated }))} size={126} />
          <p className="field-hint">Total teralokasi {money(totalAllocated)} dari target {money(totalTarget)}.</p>
        </div>
      ) : null}

      <div className="grid c2">
        {goals.map((g) => (
          <button type="button" key={g.id} className="card goal-card" onClick={() => openGoal(g)}>
            <div className="row">
              <h2 style={{ margin: 0 }}>{g.name}</h2>
              <span className={"tag push " + (g.status === "active" ? "posted" : "expense")}>{g.status === "active" ? "aktif" : "selesai"}</span>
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
              <span className="muted" style={{ fontSize: 12.5 }}>{g.status === "active" ? "Ketuk kartu untuk atur alokasi" : "Target selesai"}</span>
            </div>
          </button>
        ))}
        {goals.length === 0 ? <p className="muted">Belum ada target.</p> : null}
      </div>

      <Modal open={!!sel} onClose={() => setSel(null)} title={sel ? `Atur alokasi · ${sel.name}` : "Atur alokasi"} subtitle={sel ? `${money(sel.allocated)} teralokasi dari ${money(sel.target_amount)}` : undefined}>
        {sel ? (
          <div className="alloc-form">
            <div className="alloc-progress">
              <div className="row" style={{ margin: 0 }}>
                <span className="muted">Progres</span>
                <b className="push">{pct(sel.allocated, sel.target_amount)}%</b>
              </div>
              <div className="bar" style={{ margin: "8px 0 6px" }}>
                <span style={{ width: pct(sel.allocated, sel.target_amount) + "%" }} />
              </div>
              <div className="row" style={{ margin: 0 }}>
                <span>{money(sel.allocated)} terkumpul</span>
                <span className="muted push">Target {money(sel.target_amount)}{sel.target_date ? ` · ${sel.target_date}` : ""}</span>
              </div>
            </div>
            <div className="field">
              <label htmlFor="dompet-sumber-1">Dompet sumber</label>
              <select id="dompet-sumber-1" value={alloc.wallet_id} onChange={(e) => setAlloc({ ...alloc, wallet_id: e.target.value })}>
                <option value="">Pilih dompet…</option>
                {(wallets ?? []).map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}{w.balance != null ? ` · ${money(w.balance)}` : ""}
                  </option>
                ))}
              </select>
            </div>
            <div className="field">
              <label htmlFor="jumlah-alokasi-2">Jumlah alokasi</label>
              <input id="jumlah-alokasi-2" value={alloc.amount} onChange={(e) => setAlloc({ ...alloc, amount: e.target.value })} placeholder="contoh 500000" inputMode="decimal" />
              <p className="field-hint">Dana dikunci dari dompet untuk target ini; tidak tercatat sebagai pengeluaran.</p>
            </div>
            <button type="button" className="alloc-submit" disabled={!alloc.wallet_id || !alloc.amount} onClick={allocate}>Alokasikan</button>
            {allocs.length > 0 ? (
              <div className="alloc-history">
                <small className="alloc-label">Riwayat alokasi</small>
                {allocs.map((a) => (
                  <div key={a.id} className="alloc-row">
                    <span>{a.wallet_name}<em>{a.status}</em></span>
                    <b>{money(a.amount)}</b>
                    {a.status === "active" ? <button type="button" className="ghost small" onClick={() => release(sel, a.id)}>Rilis</button> : null}
                  </div>
                ))}
              </div>
            ) : (
              <p className="field-hint">Belum ada alokasi pada target ini.</p>
            )}
            <div className="alloc-actions">
              <button type="button" className="ghost" onClick={() => startEdit(sel)}>Ubah target</button>
              {sel.status === "active" ? (
                <button type="button" className="ghost" onClick={() => close(sel)}>Tandai selesai</button>
              ) : null}
            </div>
            {msg ? <p className="ok">{msg}</p> : null}
            {ferr ? <p className="err">{ferr}</p> : null}
          </div>
        ) : null}
      </Modal>

      <Modal open={formOpen} onClose={() => { setFormOpen(false); setEditId(null); }} title={editId ? "Ubah target" : "Target baru"}>
      <form onSubmit={submit}>
        <div className="form">
          <div>
            <label htmlFor="nama-3">Nama</label>
            <input id="nama-3" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} required />
          </div>
          <div>
            <label htmlFor="jumlah-target-4">Jumlah target</label>
            <input id="jumlah-target-4" value={form.target_amount} onChange={(e) => setForm({ ...form, target_amount: e.target.value })} inputMode="decimal" required />
          </div>
          <div>
            <label htmlFor="tanggal-target-5">Tanggal target</label>
            <input id="tanggal-target-5" type="date" value={form.target_date} onChange={(e) => setForm({ ...form, target_date: e.target.value })} />
          </div>
          <div>
            <label htmlFor="pemilik-6">Pemilik</label>
            <select id="pemilik-6" value={form.owner_member_id} onChange={(e) => setForm({ ...form, owner_member_id: e.target.value })}>
              <option value="">— umum —</option>
              {(members ?? []).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
          </div>
          <div className="wide">
            <label htmlFor="keterangan-7">Keterangan</label>
            <input id="keterangan-7" value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          </div>
          <div className="row wide">
            <button type="submit">{editId ? "Simpan perubahan" : "Simpan"}</button>
            {editId ? (
              <button type="button" className="ghost" onClick={() => { setEditId(null); setFormOpen(false); setForm(emptyForm); }}>Batal</button>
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