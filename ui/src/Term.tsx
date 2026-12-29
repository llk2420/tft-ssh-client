import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebglAddon } from "@xterm/addon-webgl";
import { forwardRef, useCallback, useEffect, useImperativeHandle, useRef, useState } from "react";
import { at, call, openSession, serialText, type Spec, type State } from "./api";
import { BACKUP, detectVendor, VENDORS, type Vendor } from "./library";
import { cleanPaste, colorize, explain, hidden, stripAnsi, tokens } from "./smart";
import { TERM_THEMES } from "./themes";
import { Ask, Check, Field, msg, stamp, useEnv } from "./ui";

export type Phase = "connecting" | "ask" | "on" | "off";
export interface TabInfo { phase: Phase; name?: string; hostId?: number | null; recording?: boolean; vendor?: Vendor | null }
export interface TermHandle { insert(t: string): void; focus(): void; find(): void; reconnect(replace?: boolean): void; backup(): void; record(on: boolean): void; secret(cred: number, field: string): void; sendBreak(): void; vendor(): Vendor | null }
type Panel = Extract<State, { type: "hostKey" | "login" | "error" | "exit" }> | null;

export const Term = forwardRef<TermHandle, { spec: Spec; active: boolean; onInfo(i: Partial<TabInfo>): void; onClose(): void; onPing(ip: string): void; onOther(p: "ssh" | "telnet"): void }>(function Term({ spec, active, onInfo, onClose, onPing, onOther }, handle) {
  const env = useEnv();
  const now = useRef({ env, onInfo, onPing, active }); now.current = { env, onInfo, onPing, active };
  const box = useRef<HTMLDivElement>(null);
  const term = useRef<Terminal>(null!); const fit = useRef<FitAddon>(null!); const search = useRef<SearchAddon>(null!);
  const id = useRef<number | null>(null); const gen = useRef(0); const zoom = useRef(0);
  const tap = useRef<((s: string) => void) | null>(null);
  const seen = useRef(""); const legacy = useRef<boolean | null>(null);
  const [panel, setPanel] = useState<Panel>(null);
  const [finding, setFinding] = useState(false); const [query, setQuery] = useState(""); const [cased, setCased] = useState(false); const [count, setCount] = useState("");
  const [tip, setTip] = useState<{ x: number; y: number; lines: string[] } | null>(null);
  const [phase, setPhaseState] = useState<Phase>("connecting");
  const setPhase = (p: Phase) => { setPhaseState(p); now.current.onInfo({ phase: p }); };
  const device = spec.kind === "ssh" || spec.kind === "telnet";
  /** fala com um equipamento: rede ou console */
  const gear = device || spec.kind === "serial";
  const note = (t: string) => term.current.write(`\r\n\x1b[90m[${t}]\x1b[0m\r\n`);

  const lastLine = () => { const b = term.current.buffer.active; return b.getLine(b.baseY + b.cursorY)?.translateToString(true) ?? ""; };
  const vendor = () => detectVendor(lastLine(), seen.current);

  const connect = useCallback(async (replace = false) => {
    const me = ++gen.current;
    if (id.current !== null) { call("session_close", { id: id.current }).catch(() => {}); id.current = null; }
    setPanel(null); setPhase("connecting"); seen.current = "";
    const dec = new TextDecoder(); const t = term.current;
    if (gear) t.write(`${t.buffer.active.cursorX ? "\r\n" : ""}\x1b[90m${device ? `Conectando a ${at(spec.address, spec.port, spec.kind)}` : spec.kind === "serial" ? `Abrindo ${serialText(spec)}` : ""}…\x1b[0m\r\n`);
    const size = { cols: t.cols, rows: t.rows };
    const open = device ? { kind: spec.kind, address: spec.address, port: spec.port, legacy: legacy.current, replaceEquipment: replace, ...size } : { ...spec, ...size };
    try {
      const sid = await openSession(open, (m) => {
        if (me !== gen.current) return;
        if (m instanceof ArrayBuffer || Array.isArray(m)) {
          const s = dec.decode(m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m), { stream: true });
          if (gear && seen.current.length < 20000) seen.current += stripAnsi(s);
          tap.current?.(s);
          t.write(gear && now.current.env.prefs.colors ? colorize(s) : s);
          return;
        }
        switch (m.type) {
          case "connected": setPanel(null); setPhase("on"); now.current.onInfo({ hostId: m.hostId }); if (spec.kind === "serial") note("porta aberta. Se nada aparecer, aperte Enter"); if (now.current.active) t.focus(); break;
          case "name": now.current.onInfo({ name: m.saved ?? m.name }); if (m.saved) note(`o equipamento se identifica como “${m.name}”, mas está salvo como “${m.saved}”`); break;
          case "notice": note(m.text); break;
          case "recording": now.current.onInfo({ recording: m.on }); break;
          case "hostKey": setPanel(m); setPhase("ask"); break;
          case "login": setPanel(m); if (!m.telnet) setPhase("ask"); break;
          case "error": case "exit": id.current = null; setPanel(m); setPhase("off"); break;
        }
      });
      if (me !== gen.current) { call("session_close", { id: sid }).catch(() => {}); return; }
      id.current = sid;
      if (!gear) { setPhase("on"); if (now.current.active) t.focus(); }
      call("session_resize", { id: sid, cols: t.cols, rows: t.rows }).catch(() => {});
    } catch (x) { if (me === gen.current) { setPanel({ type: "error", kind: "open", message: msg(x) }); setPhase("off"); } }
  }, []);

  const paste = (raw: string) => {
    const bad = hidden(raw); const s = cleanPaste(raw); const p = now.current.env;
    const lines = s.replace(/\n$/, "").split("\n").length;
    const go = (x: string) => { term.current.paste(x); term.current.focus(); };
    if (!gear || !p.prefs.confirmPaste || (!s.includes("\n") && !bad)) return go(raw === s ? raw : s);
    p.show(<PasteBox text={s} lines={lines} bad={bad} go={go} onClose={() => { p.show(null); term.current.focus(); }} />);
  };

  useEffect(() => {
    const p = now.current.env.prefs;
    const t = new Terminal({ cursorBlink: true, scrollback: 30000, allowProposedApi: true, fontFamily: '"JetBrains Mono Variable", "Cascadia Mono", Consolas, monospace', fontSize: p.font, theme: TERM_THEMES[p.term][1], ...(spec.kind === "local" && navigator.userAgent.includes("Windows") ? { windowsPty: { backend: "conpty" as const } } : {}) });
    const f = new FitAddon(), s = new SearchAddon({ highlightLimit: 1000 });
    t.loadAddon(f); t.loadAddon(s); t.open(box.current!);
    try { const g = new WebglAddon(); g.onContextLoss(() => g.dispose()); t.loadAddon(g); } catch { /* sem aceleração: usa o desenho comum */ }
    term.current = t; fit.current = f; search.current = s;
    s.onDidChangeResults((r) => setCount(r.resultCount ? `${r.resultIndex + 1} de ${r.resultCount}` : "nada"));
    t.onData((d) => { if (id.current !== null) call("session_write", { id: id.current, data: d }).catch(() => {}); });
    t.onResize(({ cols, rows }) => { if (id.current !== null) call("session_resize", { id: id.current, cols, rows }).catch(() => {}); });
    t.attachCustomKeyEventHandler((e) => {
      const c = e.ctrlKey && !e.altKey, k = e.key.toLowerCase(), down = e.type === "keydown";
      if (c && k === "c" && (e.shiftKey || t.hasSelection())) { if (down) { e.preventDefault(); navigator.clipboard.writeText(t.getSelection()).catch(() => note("não foi possível copiar")); t.clearSelection(); } return false; }
      if (c && k === "v") return false; // o próprio navegador cola
      if (c && !e.shiftKey && k === "f") { if (down) { e.preventDefault(); setFinding(true); } return false; }
      if (c && !e.shiftKey && k === "0") { if (down) { e.preventDefault(); zoom.current = 0; size(); } return false; }
      if (c && (k === "tab" || (e.shiftKey && ["w", "k", "n", "t"].includes(k)))) return false;
      return true;
    });
    const size = () => { t.options.fontSize = Math.max(7, Math.min(40, now.current.env.prefs.font + zoom.current)); f.fit(); };
    const el = box.current!;
    const wheel = (e: WheelEvent) => { if (!e.ctrlKey) return; e.preventDefault(); e.stopPropagation(); zoom.current += e.deltaY < 0 ? 1 : -1; size(); };
    const menu = (e: MouseEvent) => { e.preventDefault(); if (t.hasSelection()) { navigator.clipboard.writeText(t.getSelection()).catch(() => note("não foi possível copiar")); t.clearSelection(); } else navigator.clipboard.readText().then((x) => x && paste(x)).catch(() => note("não foi possível ler a área de transferência; use Ctrl+V")); };
    el.addEventListener("wheel", wheel, { capture: true, passive: false }); el.addEventListener("contextmenu", menu);
    let hover = 0;
    t.registerLinkProvider({ provideLinks(y, cb) {
      const line = t.buffer.active.getLine(y - 1)?.translateToString(true) ?? "";
      cb(tokens(line).map((k) => ({
        range: { start: { x: k.start + 1, y }, end: { x: k.end, y } }, text: k.text, decorations: { underline: false, pointerCursor: false },
        activate: (e: MouseEvent) => { if (e.ctrlKey && k.kind === "ip") now.current.onPing(k.text); },
        hover: (e: MouseEvent) => { const h = ++hover; setTimeout(async () => { if (h !== hover) return; const lines = await explain(k, now.current.env.tree.hosts); if (h === hover) setTip({ x: Math.min(e.clientX + 12, innerWidth - 300), y: Math.min(e.clientY + 16, innerHeight - 90), lines: [k.text, ...lines] }); }, 250); },
        leave: () => { hover++; setTip(null); },
      })));
    } });
    const ro = new ResizeObserver(() => { if (el.offsetWidth > 0) f.fit(); });
    ro.observe(el); f.fit();
    // a fonte embutida pode chegar depois do terminal: mede de novo
    document.fonts.load('14px "JetBrains Mono Variable"').then(() => { t.options.fontFamily += " "; f.fit(); }).catch(() => {}).finally(() => connect());
    return () => { gen.current++; hover++; ro.disconnect(); el.removeEventListener("wheel", wheel, { capture: true }); el.removeEventListener("contextmenu", menu); if (id.current !== null) call("session_close", { id: id.current }).catch(() => {}); id.current = null; t.dispose(); };
  }, []);
  useEffect(() => { const t = term.current; if (!t) return; t.options.theme = TERM_THEMES[env.prefs.term][1]; t.options.fontSize = env.prefs.font + zoom.current; if (box.current!.offsetWidth) fit.current.fit(); }, [env.prefs.term, env.prefs.font]);
  useEffect(() => { if (active) { fit.current?.fit(); if (!panel || (panel.type !== "login" && panel.type !== "hostKey")) term.current?.focus(); } }, [active]);

  const backup = async () => {
    const { env } = now.current; const prompt = lastLine().trim(); const v = vendor();
    if (phase !== "on" || !v) return env.toast(v ? "Conecte antes de fazer o backup." : "Deixe o terminal parado no prompt do equipamento e tente de novo.", true);
    if (tap.current) return env.toast("Já há um backup em andamento nesta aba.", true);
    let buf = "", last = Date.now(); const start = Date.now(); const sid = id.current!;
    const send = (data: string) => call("session_send", { id: sid, data });
    tap.current = (s) => { buf += s; last = Date.now(); if (/-+ ?\(?more\)? ?.{0,40}$/i.test(stripAnsi(buf.slice(-120)))) send(" ").catch(() => {}); };
    env.toast("Backup em andamento: não digite nesta aba.");
    const idle = async (ms: number) => { for (;;) { await new Promise((r) => setTimeout(r, 200)); if (id.current !== sid) throw "a conexão caiu durante o backup"; if (Date.now() - start > 300000) throw "o equipamento demorou demais para responder"; const end = stripAnsi(buf).trimEnd().split(/[\r\n]/).pop()?.trim(); if (Date.now() - last > ms && end === prompt) return; } };
    try {
      const cmds = BACKUP[v];
      for (const c of cmds.slice(0, -1)) { buf = ""; last = Date.now(); await send(c + "\r"); await idle(400); }
      buf = ""; last = Date.now(); await send(cmds.at(-1)! + "\r"); await idle(1500);
      const text = stripAnsi(buf).replace(/ *-+ ?\(?more\)? ?[^\r\n]*?(?:\x08+ *\x08*|\r +\r|\r)/gi, "").replace(/[\x08]/g, "").replace(/\r+\n/g, "\n").replace(/\r/g, "").split("\n").slice(1, -1).join("\n").trim();
      if (text.split("\n").length < 3) throw `a resposta veio curta demais para ser a configuração: ${text.slice(0, 120)}`;
      const h = env.tree.hosts.find((h) => device && h.address === spec.address && h.port === spec.port);
      const path = await call<string>("backup_save", { name: h?.name ?? h?.detectedName ?? (device ? spec.address : spec.kind === "serial" ? `console ${spec.path}` : "backup"), stamp: stamp(), content: text.replace(/\n/g, "\r\n") + "\r\n" });
      env.toast(`Backup salvo em ${path}`);
    } catch (x) { env.toast(`Backup não salvo: ${msg(x)}`, true); } finally { tap.current = null; }
  };
  useImperativeHandle(handle, () => ({
    insert: (t) => { if (id.current !== null) call("session_write", { id: id.current, data: t }); term.current.focus(); }, focus: () => term.current.focus(), find: () => setFinding(true),
    reconnect: (r) => connect(r), backup, vendor, record: (on) => { if (id.current !== null) call("session_record", { id: id.current, on }); },
    sendBreak: () => { if (id.current !== null) call("session_break", { id: id.current }).catch((x) => env.toast(msg(x), true)); term.current.focus(); },
    secret: (credentialId, field) => { if (id.current !== null) call("session_send_secret", { id: id.current, credentialId, field }).catch((x) => env.toast(msg(x), true)); term.current.focus(); },
  }));
  const answer = (a: Record<string, unknown>) => { setPanel(null); if (id.current !== null) call("session_answer", { id: id.current, answer: a }).catch((x) => env.toast(msg(x), true)); if (phase === "on") term.current.focus(); else setPhase("connecting"); };
  const find = (q: string, back = false, cs = cased, inc = false) => { const o = { caseSensitive: cs, incremental: inc, decorations: { matchBackground: "#7c5e10", matchOverviewRuler: "#e8b95b", activeMatchBackground: "#c2410c", activeMatchColorOverviewRuler: "#f97316" } }; if (!q) { search.current.clearDecorations(); setCount(""); } else back ? search.current.findPrevious(q, o) : search.current.findNext(q, o); };
  const endFind = () => { setFinding(false); search.current.clearDecorations(); term.current.focus(); };

  return (
    <div className="term" style={{ display: active ? "flex" : "none", background: TERM_THEMES[env.prefs.term][1].background }}>
      <div className="screen" ref={box} />
      {finding && <div className="find" onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Escape") endFind(); if (e.key === "Enter") find(query, !e.shiftKey); }}>
        <input autoFocus placeholder="Buscar no terminal" value={query} onChange={(e) => { setQuery(e.target.value); find(e.target.value, true); }} /><span>{count}</span>
        <button className={"icon" + (cased ? " on" : "")} title="Diferenciar maiúsculas" onClick={() => { setCased(!cased); find(query, true, !cased); }}>Aa</button>
        <button className="icon" title="Anterior (Enter)" onClick={() => find(query, true)}>↑</button><button className="icon" title="Próxima (Shift+Enter)" onClick={() => find(query)}>↓</button><button className="icon" title="Fechar (Esc)" onClick={endFind}>✕</button></div>}
      {tip && <div className="tip" role="tooltip" style={{ left: tip.x, top: tip.y }}>{tip.lines.map((l, i) => i ? <div key={i}>{l}</div> : <b key={i}>{l}</b>)}</div>}
      {panel?.type === "hostKey" && <KeyPanel k={panel} go={(accept) => answer({ type: "hostKey", accept })} />}
      {panel?.type === "login" && device && <LoginPanel p={panel} address={spec.address} go={(login) => answer({ type: "login", login })} cancel={() => panel.telnet ? answer({ type: "hostKey", accept: false }) : onClose()} />}
      {(panel?.type === "error" || panel?.type === "exit") && <div className="bar" role="alert"><span className="grow pre">{panel.type === "error" && panel.kind === "hostkey-changed" ? <><b>Conexão bloqueada: </b>{panel.message}{"\n"}Pode ser um equipamento trocado, ou alguém interceptando a conexão.</> : panel.message}</span>
        {panel.type === "error" && panel.kind === "hostkey-changed" && <button className="danger" onClick={() => env.show(<Ask title="É mesmo outro equipamento?" ok="Sim, é outro equipamento" danger onClose={() => env.show(null)} run={() => connect(true)} text={<p>Confirme só se você sabe que ele foi trocado ou reinstalado, ou que o IP passou para outro. O TFT SSH Client mostra a chave nova para conferir e esquece o nome, o login e o histórico do antigo.</p>} />)}>É outro equipamento…</button>}
        {panel.type === "error" && panel.kind === "algorithms" && <button onClick={() => { legacy.current = true; connect(); }} title="Algoritmos fracos, só para equipamento que não dá para atualizar. Fica salvo neste host.">Conectar com algoritmos antigos</button>}
        {panel.type === "error" && panel.kind === "refused" && device && <button onClick={() => onOther(spec.kind === "ssh" ? "telnet" : "ssh")}>Tentar por {spec.kind === "ssh" ? "Telnet" : "SSH"}</button>}
        <button onClick={onClose}>Fechar aba</button><button className="primary" onClick={() => connect()}>{panel.type === "exit" ? (gear ? "Reconectar" : "Abrir de novo") : "Tentar de novo"}</button></div>}
    </div>
  );
});

function PasteBox({ text, lines, bad, go, onClose }: { text: string; lines: number; bad: number; go(t: string): void; onClose(): void }) {
  const [v, setV] = useState(text);
  return <Ask title={lines > 1 ? `Colar ${lines} linhas no equipamento?` : "Colar no equipamento?"} ok="Colar" onClose={onClose} run={() => { setTimeout(() => go(v), 0); }}
    text={<><p>Cada linha terminada com Enter vira um comando. {bad > 0 && <b>Tirei {bad} caractere(s) invisível(is), que podem esconder um comando.</b>}</p><textarea rows={Math.min(14, lines + 1)} value={v} spellCheck={false} onChange={(e) => setV(e.target.value)} aria-label="Texto a colar" /></>} />;
}
function KeyPanel({ k, go }: { k: Extract<State, { type: "hostKey" }>; go(ok: boolean): void }) {
  return <div className="panel" role="dialog" aria-label="Chave do servidor"><h2>{k.previous ? "Chave nova do servidor" : "Primeira conexão com este servidor"}</h2>
    <p>Confira se a impressão digital é a do equipamento em <b>{at(k.address, k.port, "ssh")}</b>. Se ela mudar depois, o TFT SSH Client bloqueia a conexão.</p>
    <dl><dt>Algoritmo</dt><dd>{k.algorithm}</dd><dt>Impressão digital</dt><dd className="mono">{k.fingerprint}</dd>{k.previous && <><dt>Anterior</dt><dd className="mono">{k.previous}</dd></>}</dl>
    <footer><button autoFocus onClick={() => go(false)}>Cancelar</button><button className="primary" onClick={() => go(true)}>Confiar e conectar</button></footer></div>;
}
function LoginPanel({ p, address, go, cancel }: { p: Extract<State, { type: "login" }>; address: string; go(l: Record<string, unknown>): void; cancel(): void }) {
  const { creds } = useEnv();
  const list = creds.credentials.filter((c) => !p.telnet || (c.telnet && !c.keyPath));
  const [cred, setCred] = useState(list.length ? String(list[0].id) : "");
  const [mode, setMode] = useState<"saved" | "password" | "key">(list.length && !p.reason ? "saved" : "password");
  const [v, setV] = useState({ username: "", password: "", keyPath: "", passphrase: "", enable: "", saveAs: "" });
  const [save, setSave] = useState(false); const [remember, setRemember] = useState(true); const [keys, setKeys] = useState<string[]>([]);
  useEffect(() => { if (mode === "key" && !keys.length) call<string[]>("key_files").then((k) => { setKeys(k); if (k[0]) setV((v) => ({ ...v, keyPath: v.keyPath || k[0] })); }).catch(() => {}); }, [mode]);
  const f = (n: keyof typeof v, label: string, type = "text", auto = false) => <Field label={label}><input key={n} autoFocus={auto} type={type} value={v[n]} autoComplete="off" spellCheck={false} onChange={(e) => setV({ ...v, [n]: e.target.value })} list={n === "keyPath" ? "chaves" : undefined} /></Field>;
  return <form className="panel" role="dialog" aria-label="Login" onSubmit={(e) => { e.preventDefault(); mode === "saved" ? go({ credentialId: Number(cred), remember }) : go({ username: v.username, password: mode === "password" ? v.password : null, keyPath: mode === "key" ? v.keyPath : null, passphrase: mode === "key" ? v.passphrase : null, enable: v.enable, saveAs: save ? v.saveAs || `${v.username} (${address})` : null, remember: save }); }}>
    <h2>Entrar em {address}</h2>
    {p.telnet && <p className="warn">O Telnet não é criptografado: usuário e senha passam legíveis pela rede.</p>}
    {p.reason && <p className="error" role="alert">{p.reason}</p>}
    <div className="seg">{list.length > 0 && <button type="button" className={mode === "saved" ? "on" : ""} onClick={() => setMode("saved")}>Login salvo</button>}<button type="button" className={mode === "password" ? "on" : ""} onClick={() => setMode("password")}>Usuário e senha</button>{!p.telnet && <button type="button" className={mode === "key" ? "on" : ""} onClick={() => setMode("key")}>Chave SSH</button>}</div>
    {mode === "saved" ? <><Field label="Login"><select autoFocus value={cred} onChange={(e) => setCred(e.target.value)}>{list.map((c) => <option key={c.id} value={c.id}>{c.name} ({c.username})</option>)}</select></Field><Check on={remember} set={setRemember}>Usar sempre neste equipamento</Check></> : <>
      {f("username", "Usuário", "text", true)}{mode === "password" ? f("password", "Senha", "password") : <>{f("keyPath", "Arquivo da chave privada")}<datalist id="chaves">{keys.map((k) => <option key={k} value={k} />)}</datalist>{f("passphrase", "Senha da chave, se tiver", "password")}</>}
      <Check on={save} set={setSave}>Salvar no Cofre do Windows e usar sempre neste equipamento</Check>
      {save && <>{f("saveAs", "Nome deste login")}{f("enable", "Senha do enable (opcional)", "password")}</>}</>}
    <footer><button type="button" onClick={cancel}>{p.telnet ? "Digitar no terminal" : "Cancelar"}</button><button className="primary">Entrar</button></footer></form>;
}
export { VENDORS };
