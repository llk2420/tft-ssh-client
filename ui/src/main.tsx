import "@fontsource-variable/jetbrains-mono";
import "@xterm/xterm/css/xterm.css";
import "./style.css";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createRef, useCallback, useEffect, useMemo, useRef, useState, type ReactNode, type RefObject } from "react";
import { createRoot } from "react-dom/client";
import { at, call, label, parseTarget, serialText, type Creds, type Protocol, type Spec, type Tree } from "./api";
import { HistoryBox, LibraryBox, SettingsBox } from "./Boxes";
import { SerialBox } from "./SerialBox";
import { Sidebar } from "./Sidebar";
import { Term, type TabInfo, type TermHandle } from "./Term";
import { loadPrefs, savePrefs, type Prefs } from "./themes";
import { Ask, EnvCtx, Menu, msg, type Env, type MenuItem } from "./ui";

interface Tab { key: number; spec: Spec; info: TabInfo; ref: RefObject<TermHandle | null> }
const SHELLS: Record<string, string> = { powershell: "PowerShell", cmd: "Prompt de comando", wsl: "Linux (WSL)" };
let next = 1;

function App() {
  const [tree, setTree] = useState<Tree>({ folders: [], hosts: [], shortcuts: [] }); const [creds, setCreds] = useState<Creds>({ credentials: [], groups: [] });
  const [prefs, setP] = useState(loadPrefs); const [box, show] = useState<ReactNode>(null); const [toastv, setToast] = useState<{ text: string; bad?: boolean; n: number } | null>(null);
  const [tabs, setTabs] = useState<Tab[]>([]); const [cur, setCur] = useState(0); const [menu, setMenu] = useState<{ x: number; y: number; items: MenuItem[] } | null>(null);
  const [target, setTarget] = useState(""); const [proto, setProto] = useState<Protocol>("ssh"); const bar = useRef<HTMLInputElement>(null);
  const setPrefs = useCallback((p: Partial<Prefs>) => setP((o) => { const n = { ...o, ...p }; savePrefs(n); return n; }), []);
  const toast = useCallback((text: string, bad?: boolean) => setToast({ text, bad, n: Date.now() }), []);
  useEffect(() => { if (!toastv) return; const t = setTimeout(() => setToast(null), toastv.bad ? 9000 : 6000); return () => clearTimeout(t); }, [toastv]);
  useEffect(() => { document.documentElement.dataset.theme = prefs.ui; }, [prefs.ui]);
  const load = useCallback(() => { call<Tree>("tree").then(setTree).catch((x) => toast(msg(x), true)); call<Creds>("credentials").then(setCreds).catch((x) => toast(msg(x), true)); }, []);

  const open = useCallback((spec: Spec) => { const t: Tab = { key: next++, spec, info: { phase: "connecting" }, ref: createRef() }; setTabs((o) => [...o, t]); setCur(t.key); }, []);
  const info = (key: number, i: Partial<TabInfo>) => { setTabs((o) => o.map((t) => (t.key === key ? { ...t, info: { ...t.info, ...i } } : t))); if (i.hostId !== undefined || i.name) load(); };
  const close = useCallback((keys: number[], force = false) => {
    const live = tabs.filter((t) => keys.includes(t.key) && t.info.phase === "on" && ["ssh", "telnet", "serial"].includes(t.spec.kind));
    const go = () => { const left = tabs.filter((t) => !keys.includes(t.key)); if (keys.includes(cur)) { const i = tabs.findIndex((t) => t.key === cur); setCur((left[Math.min(i, left.length - 1)] ?? { key: 0 }).key); } setTabs(left); };
    if (live.length > 1 && !force) show(<Ask title={`Fechar ${keys.length} abas?`} ok="Fechar abas" danger onClose={() => show(null)} text={<p>{live.length} conexões abertas serão encerradas.</p>} run={go} />); else go();
  }, [tabs, cur]);

  useEffect(() => {
    load(); const un = listen("changed", load);
    const p = new URLSearchParams(location.search), k = p.get("kind"), a = p.get("address");
    if ((k === "ssh" || k === "telnet") && a) { const t = parseTarget(a.includes(":") ? `[${a}]:${p.get("port")}` : `${a}:${p.get("port")}`, k); if (t) open({ kind: k, ...t }); }
    return () => { un.then((f) => f()); };
  }, []);
  const now = useRef({ tabs, cur, close, open }); now.current = { tabs, cur, close, open };
  const library = () => { const t = now.current.tabs.find((t) => t.key === now.current.cur); if (t && ["ssh", "telnet", "serial"].includes(t.spec.kind)) show(<LibraryBox vendor={t.ref.current?.vendor() ?? null} insert={(x) => t.ref.current?.insert(x)} onClose={() => { show(null); t.ref.current?.focus(); }} />); else toast("A biblioteca escreve comandos em uma aba de SSH, Telnet ou serial. Abra uma primeiro."); };
  useEffect(() => { const key = (e: KeyboardEvent) => { const c = now.current; const k = e.key.toLowerCase(); if (!e.ctrlKey || e.altKey) return;
    const i = c.tabs.findIndex((t) => t.key === c.cur);
    if (k === "tab" && c.tabs.length) { e.preventDefault(); setCur(c.tabs[(i + (e.shiftKey ? -1 : 1) + c.tabs.length) % c.tabs.length].key); }
    else if (e.shiftKey && k === "w" && c.cur) { e.preventDefault(); c.close([c.cur]); } else if (e.shiftKey && k === "n") { e.preventDefault(); c.open({ kind: "net", command: null }); }
    else if (e.shiftKey && k === "t") { e.preventDefault(); c.open({ kind: "local", shell: "powershell" }); } else if (e.shiftKey && k === "k") { e.preventDefault(); library(); }
    else if (["r", "p", "g", "j"].includes(k) && !(e.target as HTMLElement).closest(".xterm")) e.preventDefault(); };
    addEventListener("keydown", key); return () => removeEventListener("keydown", key); }, []);

  const hostOf = (t: Tab) => { const s = t.spec; return s.kind === "ssh" || s.kind === "telnet" ? tree.hosts.find((h) => h.address === s.address && h.port === s.port && h.protocol === s.kind) : undefined; };
  const title = (t: Tab) => { const s = t.spec; if (s.kind === "local") return SHELLS[s.shell]; if (s.kind === "serial") return s.path; if (s.kind === "net") return s.command ? s.command.split(" ").slice(0, 2).join(" ") : "Rede"; const h = hostOf(t); return h ? label(h) : (t.info.name ?? s.address); };
  const active = tabs.find((t) => t.key === cur);
  useEffect(() => { getCurrentWindow().setTitle(active ? `${title(active)} – TFT SSH Client` : "Twenty-four Twenty SSH Client").catch(() => {}); }, [active, tree]);
  const connect = () => { const t = parseTarget(target, proto); if (!t) return toast("Digite um IP ou nome, com :porta se precisar. Ex.: 10.0.0.1:2222", true); const saved = tree.hosts.filter((h) => h.address === t.address); const kind = saved.length === 1 && !/[:\]]\d+$/.test(target.trim()) ? saved[0].protocol : proto; open({ kind, address: t.address, port: saved.length === 1 && kind === saved[0].protocol && !/:\d+$/.test(target.trim()) ? saved[0].port : t.port }); setTarget(""); };
  const tool = (cmd: (h: string) => string, what: string) => { const raw = target.trim(); const s = active?.spec; const t = raw ? raw : s && (s.kind === "ssh" || s.kind === "telnet") ? s.address : ""; if (!t) { bar.current?.focus(); return toast(`Digite o IP ou nome na barra para ${what}.`); } if (!/^[\w.\-:%[\]/ ,]+$/.test(t) || t.startsWith("-")) return toast("endereço inválido", true); open({ kind: "net", command: cmd(t) }); };
  const serial = () => show(<SerialBox open={open} onClose={() => show(null)} />);
  const typeLogin = (t: Tab) => show(<Ask title="Digitar login salvo" ok="Digitar" onClose={() => show(null)} text={<p>Escreve no console e aperta Enter. A senha não passa pela tela do programa.</p>} fields={[{ name: "c", label: "Login", value: String(creds.credentials[0].id), options: creds.credentials.map((c) => [String(c.id), `${c.name} (${c.username})`]) }, { name: "f", label: "O que digitar", value: "username", options: [["username", "Usuário"], ["password", "Senha"], ["enable", "Senha do enable"]] }]} run={(v) => t.ref.current?.secret(Number(v.c), v.f)} />);
  const testPort = () => { const raw = target.trim() || (active && "address" in active.spec ? active.spec.address : ""); const t = parseTarget(raw, "ssh"); const has = /[:\]]\d+$/.test(raw) && t; show(<Ask title="Testar porta" ok="Testar" onClose={() => show(null)} fields={[{ name: "h", label: "IP ou nome (público ou de LAN)", value: t?.address ?? raw }, { name: "p", label: "Portas", value: has ? String(t.port) : "22,23,80,443", hint: "Separe por vírgula. Intervalo: 8000-8010." }]} run={(v) => { if (!parseTarget(v.h, "ssh")) throw "endereço inválido"; if (!/^[\d,\- ]+$/.test(v.p)) throw "portas inválidas"; open({ kind: "net", command: `porta ${v.h.trim()} ${v.p.replace(/\s+/g, "")}` }); }} />); };
  const tabMenu = (t: Tab): MenuItem[] => { const h = hostOf(t), dev = !!h, r = t.ref.current; const on = t.info.phase === "on"; return [
    ...(dev ? [{ label: "Backup da configuração", off: !on, run: () => { setCur(t.key); r?.backup(); } }, { label: "Histórico…", run: () => show(<HistoryBox host={h} onRecord={(x) => r?.record(x)} onClose={() => show(null)} />) },
      ...(h.credentialId ? [{ label: "Digitar a senha salva", off: !on, run: () => r?.secret(h.credentialId!, "password") }, { label: "Digitar a senha do enable", off: !on || !creds.credentials.find((c) => c.id === h.credentialId)?.hasEnable, run: () => r?.secret(h.credentialId!, "enable") }] : []), "-" as const,
      { label: "Ping contínuo", run: () => open({ kind: "net", command: `ping ${h.address} -t` }) }, { label: "MTR", run: () => open({ kind: "net", command: `mtr ${h.address}` }) }, "-" as const] : []),
    ...(t.spec.kind === "serial" ? [{ label: "Backup da configuração", off: !on, run: () => { setCur(t.key); r?.backup(); } }, { label: "Digitar login salvo…", off: !on || !creds.credentials.length, run: () => typeLogin(t) }, { label: "Enviar Break", off: !on, run: () => r?.sendBreak() }, "-" as const] : []),
    ...("address" in t.spec ? [{ label: "Duplicar aba", run: () => open(t.spec) }] : []), { label: "Reconectar", run: () => r?.reconnect() }, "-", { label: "Fechar", run: () => close([t.key]) }, { label: "Fechar as outras", off: tabs.length < 2, run: () => close(tabs.filter((x) => x.key !== t.key).map((x) => x.key)) }, { label: "Fechar todas", run: () => close(tabs.map((x) => x.key)) } ]; };
  const env = useMemo<Env>(() => ({ tree, creds, prefs, setPrefs, show, toast }), [tree, creds, prefs]);
  const below = (e: React.MouseEvent, items: MenuItem[]) => { const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.left, y: r.bottom + 4, items }); };

  return <EnvCtx.Provider value={env}>
    <div className="top"><button className="icon" title="Mostrar ou esconder as sessões" aria-label="Mostrar ou esconder as sessões" onClick={() => setPrefs({ sidebarOpen: !prefs.sidebarOpen })}>☰</button>
      <form className="connect" onSubmit={(e) => { e.preventDefault(); connect(); }}><select value={proto} onChange={(e) => setProto(e.target.value as Protocol)} aria-label="Protocolo"><option value="ssh">SSH</option><option value="telnet">Telnet</option></select>
        <input ref={bar} autoFocus value={target} onChange={(e) => setTarget(e.target.value)} placeholder="IP, nome ou host:porta" aria-label="Endereço" list="salvos" spellCheck={false} /><datalist id="salvos">{tree.hosts.map((h) => <option key={h.id} value={at(h.address, h.port, h.protocol)}>{label(h)}</option>)}</datalist><button className="primary">Conectar</button></form>
      <button onClick={serial} title="Console por cabo serial (COM)">Serial</button>
      <div className="tools"><button onClick={() => tool((h) => `ping ${h} -t`, "pingar")}>Ping</button><button onClick={() => tool((h) => `tracert ${h}`, "traçar o caminho")}>Tracert</button><button onClick={() => tool((h) => `mtr ${h}`, "abrir o MTR")}>MTR</button><button onClick={testPort}>Porta</button></div>
      <span className="grow" /><button onClick={library} title="Ctrl+Shift+K">Comandos</button><button onClick={() => call("claude_open").catch((x) => toast(msg(x), true))} title="Abre o site claude.ai em outra janela">Claude</button><button onClick={() => show(<SettingsBox onClose={() => show(null)} />)}>Configurações</button></div>
    <div className="main">{prefs.sidebarOpen && <><Sidebar open={open} /><div className="grip" role="separator" aria-label="Largura das sessões" onPointerDown={(e) => { const el = e.currentTarget, x = e.clientX, w = prefs.sidebar; el.setPointerCapture(e.pointerId); el.onpointermove = (m) => setPrefs({ sidebar: Math.max(180, Math.min(560, w + m.clientX - x)) }); el.onpointerup = () => { el.onpointermove = null; }; }} /></>}
      <section className="work"><div className="tabs" role="tablist">{tabs.map((t) => <div key={t.key} role="tab" aria-selected={t.key === cur} tabIndex={0} className={"tab" + (t.key === cur ? " on" : "")} title={"address" in t.spec ? `${t.spec.kind.toUpperCase()} ${at(t.spec.address, t.spec.port, t.spec.kind)}` : t.spec.kind === "serial" ? serialText(t.spec) : title(t)} onMouseDown={(e) => { if (e.button === 0) setCur(t.key); if (e.button === 1) { e.preventDefault(); close([t.key]); } }} onKeyDown={(e) => { if (e.key === "Enter") setCur(t.key); }} onContextMenu={(e) => { e.preventDefault(); setMenu({ x: e.clientX, y: e.clientY, items: tabMenu(t) }); }}>
        <i className={"state " + t.info.phase} /><span>{title(t)}</span>{t.spec.kind === "serial" && <em className="plain">serial</em>}{t.spec.kind === "telnet" && <em title="Sem criptografia">telnet</em>}{t.info.recording && <em className="rec" title="Histórico sendo guardado">●</em>}<button className="icon" aria-label={`Fechar ${title(t)}`} onMouseDown={(e) => e.stopPropagation()} onClick={() => close([t.key])}>✕</button></div>)}
        <button className="new" title="Terminal de rede (Ctrl+Shift+N)" onClick={() => open({ kind: "net", command: null })}>+ Rede</button><button className="new" onClick={(e) => below(e, [...Object.entries(SHELLS).map(([shell, n]) => ({ label: n, run: () => open({ kind: "local" as const, shell }) })), "-", { label: "Nova janela", run: () => { call("window_open", { query: "nova=1" }).catch((x) => toast(msg(x), true)); } }])}>+ Terminal ▾</button></div>
        <div className="stage">{tabs.map((t) => <Term key={t.key} ref={t.ref} spec={t.spec} active={t.key === cur} onInfo={(i) => info(t.key, i)} onClose={() => close([t.key], true)} onPing={(ip) => open({ kind: "net", command: `ping ${ip} -t` })} onOther={(p) => { if ("address" in t.spec) { const s = t.spec; close([t.key], true); open({ kind: p, address: s.address, port: p === "ssh" ? 22 : 23 }); } }} />)}
          {!tabs.length && <div className="welcome"><h1>Twenty-four Twenty</h1><h2>SSH Client</h2><p>Digite um IP na barra de cima para conectar, ou abra uma ferramenta.</p><div><button className="primary" onClick={() => open({ kind: "net", command: null })}>Terminal de rede</button><button onClick={serial}>Porta serial</button><button onClick={() => open({ kind: "local", shell: "powershell" })}>PowerShell</button></div></div>}</div></section></div>
    {menu && <Menu {...menu} onClose={() => setMenu(null)} />}{box}{toastv && <div className={"toast" + (toastv.bad ? " bad" : "")} role="status" onClick={() => setToast(null)}>{toastv.text}</div>}
  </EnvCtx.Provider>;
}
addEventListener("contextmenu", (e) => { if (!(e.target as HTMLElement).closest("input,textarea,pre")) e.preventDefault(); });
createRoot(document.getElementById("root")!).render(<App />);
