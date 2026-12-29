import { useEffect, useState } from "react";
import { call, type Serial, type Spec } from "./api";
import { Field, Modal, msg } from "./ui";

const BAUDS = [300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600];
const DEF: Serial = { path: "", baud: 9600, data: 8, parity: "none", stop: 1, flow: "none", pause: 50 };
/** Última configuração usada em cada porta; "" guarda a última porta. */
const saved = (): Record<string, Serial> => { try { return JSON.parse(localStorage.getItem("serial") ?? "{}"); } catch { return {}; } };
const keep = (s: Serial) => { try { localStorage.setItem("serial", JSON.stringify({ ...saved(), "": s, [s.path]: s })); } catch { /* sem armazenamento */ } };

export function SerialBox({ open, onClose }: { open(s: Spec): void; onClose(): void }) {
  const [ports, setPorts] = useState<{ path: string; label: string }[] | null>(null);
  const [v, setV] = useState<Serial>(() => ({ ...DEF, ...saved()[""], path: "" })); const [other, setOther] = useState(false); const [err, setErr] = useState("");
  const pick = (path: string) => setV((o) => ({ ...o, ...saved()[path], path }));
  const load = () => { setErr(""); call<{ path: string; label: string }[]>("serial_ports").then((p) => { setPorts(p); const last = saved()[""]?.path; if (p.length && !other) pick((p.find((x) => x.path === last) ?? p[0]).path); }).catch((x) => { setPorts([]); setErr(msg(x)); }); };
  useEffect(load, []);
  const sel = (k: keyof Serial, label: string, o: [string | number, string][]) => <Field label={label}><select value={v[k]} onChange={(e) => setV({ ...v, [k]: typeof v[k] === "number" ? Number(e.target.value) : e.target.value })}>{o.map(([a, b]) => <option key={a} value={a}>{b}</option>)}</select></Field>;
  const none = ports !== null && !ports.length;
  return <Modal title="Conectar por porta serial" onClose={onClose}><form onSubmit={(e) => { e.preventDefault(); const s = { ...v, path: v.path.trim() }; if (!s.path) return setErr("Escolha a porta."); keep(s); onClose(); open({ kind: "serial", ...s }); }}>
    <div className="row">{other || none
      ? <Field label="Nome da porta"><input autoFocus value={v.path} placeholder="COM3" spellCheck={false} onChange={(e) => setV({ ...v, path: e.target.value })} /></Field>
      : <Field label="Porta"><select autoFocus value={v.path} onChange={(e) => { if (e.target.value === "*") { setOther(true); setV({ ...v, path: "" }); } else pick(e.target.value); }}>{ports === null && <option value="">Procurando…</option>}{ports?.map((p) => <option key={p.path} value={p.path}>{p.label}</option>)}<option value="*">Outra porta…</option></select></Field>}
      <button type="button" className="again" onClick={load}>Atualizar</button></div>
    {none && <p className="hint">Nenhuma porta encontrada. Conecte o cabo de console e clique em Atualizar. Se continuar assim, falta instalar o driver do cabo.</p>}
    {sel("baud", "Velocidade", BAUDS.map((b) => [b, b === 9600 ? "9600 (padrão da maioria)" : b === 115200 ? "115200 (MikroTik e outros)" : String(b)]))}
    <details className="adv"><summary>Opções avançadas</summary>
      <div className="row">{sel("data", "Bits de dados", [[8, "8"], [7, "7"], [6, "6"], [5, "5"]])}{sel("parity", "Paridade", [["none", "Nenhuma"], ["even", "Par"], ["odd", "Ímpar"]])}{sel("stop", "Bits de parada", [[1, "1"], [2, "2"]])}</div>
      <div className="row">{sel("flow", "Controle de fluxo", [["none", "Nenhum"], ["hardware", "Hardware (RTS/CTS)"], ["software", "Software (XON/XOFF)"]])}{sel("pause", "Pausa por linha ao colar", [[0, "Sem pausa"], [50, "50 ms"], [100, "100 ms"], [250, "250 ms"], [500, "500 ms"], [1000, "1 s"]])}</div></details>
    {err && <p className="error" role="alert">{err}</p>}
    <footer><button type="button" onClick={onClose}>Cancelar</button><button className="primary">Conectar</button></footer></form></Modal>;
}
