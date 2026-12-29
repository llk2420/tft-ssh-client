import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import type { Creds, Tree } from "./api";
import type { Prefs } from "./themes";
export interface Env { tree: Tree; creds: Creds; prefs: Prefs; setPrefs(p: Partial<Prefs>): void; show(d: ReactNode | null): void; toast(text: string, bad?: boolean): void }
export const EnvCtx = createContext<Env>(null!);
export const useEnv = () => useContext(EnvCtx);
export const msg = (x: unknown) => (typeof x === "string" ? x : x instanceof Error ? x.message : "algo deu errado");

export function Modal({ title, children, onClose, wide }: { title: string; children: ReactNode; onClose(): void; wide?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { const el = ref.current; if (el && !el.contains(document.activeElement)) (el.querySelector<HTMLElement>("[autofocus],input,select,textarea,button.primary") ?? el).focus(); }, []);
  return (
    <div className="veil" onMouseDown={(e) => e.target === e.currentTarget && onClose()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Escape") onClose(); }}>
      <div className={"modal" + (wide ? " wide" : "")} role="dialog" aria-modal="true" aria-label={title} ref={ref} tabIndex={-1}>
        <header><h2>{title}</h2><button className="icon" aria-label="Fechar" onClick={onClose}>✕</button></header>
        {children}
      </div>
    </div>
  );
}
export function Field({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return <label className="field"><span>{label}</span>{children}{hint && <small>{hint}</small>}</label>;
}
export const Check = ({ on, set, children }: { on: boolean; set(v: boolean): void; children: ReactNode }) => <label className="check"><input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} /><span>{children}</span></label>;

/** Formulário curto: `run` recebe os valores; erro fica na tela. */
export function Ask({ title, text, fields = [], ok, danger, run, onClose }: {
  title: string; text?: ReactNode; ok: string; danger?: boolean; onClose(): void; run(v: Record<string, string>): Promise<unknown> | unknown;
  fields?: { name: string; label: string; value?: string; type?: string; hint?: string; options?: [string, string][] }[];
}) {
  const [v, setV] = useState<Record<string, string>>(() => Object.fromEntries(fields.map((f) => [f.name, f.value ?? ""])));
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  return (
    <Modal title={title} onClose={onClose}>
      <form onSubmit={async (e) => { e.preventDefault(); setBusy(true); setErr(""); try { await run(v); onClose(); } catch (x) { setErr(msg(x)); setBusy(false); } }}>
        {text && <div className="text">{text}</div>}
        {fields.map((f) => <Field key={f.name} label={f.label} hint={f.hint}>{f.options
          ? <select value={v[f.name]} onChange={(e) => setV({ ...v, [f.name]: e.target.value })}>{f.options.map(([a, b]) => <option key={a} value={a}>{b}</option>)}</select>
          : <input type={f.type ?? "text"} value={v[f.name]} autoComplete="off" spellCheck={false} onChange={(e) => setV({ ...v, [f.name]: e.target.value })} onFocus={(e) => e.target.select()} />}</Field>)}
        {err && <p className="error" role="alert">{err}</p>}
        <footer><button type="button" onClick={onClose}>Cancelar</button><button className={danger ? "danger" : "primary"} disabled={busy}>{busy ? "Aguarde…" : ok}</button></footer>
      </form>
    </Modal>
  );
}
export type MenuItem = { label: string; run(): void; danger?: boolean; off?: boolean } | "-";
export function Menu({ x, y, items, onClose }: { x: number; y: number; items: MenuItem[]; onClose(): void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });
  useEffect(() => {
    const r = ref.current!.getBoundingClientRect();
    setPos({ left: Math.max(4, Math.min(x, innerWidth - r.width - 6)), top: Math.max(4, Math.min(y, innerHeight - r.height - 6)) });
    ref.current!.querySelector<HTMLElement>("button")?.focus();
    const out = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) onClose(); };
    addEventListener("mousedown", out, true); addEventListener("blur", onClose);
    return () => { removeEventListener("mousedown", out, true); removeEventListener("blur", onClose); };
  }, []);
  const move = (d: number) => { const b = [...ref.current!.querySelectorAll<HTMLElement>("button:not(:disabled)")]; b[(b.indexOf(document.activeElement as HTMLElement) + d + b.length) % b.length]?.focus(); };
  return <div className="menu" role="menu" ref={ref} style={pos} onContextMenu={(e) => e.preventDefault()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Escape") onClose(); if (e.key === "ArrowDown") { e.preventDefault(); move(1); } if (e.key === "ArrowUp") { e.preventDefault(); move(-1); } }}>
    {items.map((i, n) => i === "-" ? <hr key={n} /> : <button key={n} role="menuitem" disabled={i.off} className={i.danger ? "bad" : ""} onClick={() => { onClose(); i.run(); }}>{i.label}</button>)}
  </div>;
}
export const when = (s: number) => new Date(s * 1000).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" });
export const stamp = () => { const d = new Date(), p = (n: number) => String(n).padStart(2, "0"); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}h${p(d.getMinutes())}`; };
