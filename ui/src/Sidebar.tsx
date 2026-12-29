import { useMemo, useRef, useState, type DragEvent, type ReactNode } from "react";
import { at, call, label, type Folder, type Host, type Item, type Spec } from "./api";
import { Ask, Check, Field, Menu, Modal, msg, useEnv, when, type MenuItem } from "./ui";
import { HistoryBox } from "./Boxes";

export function HostBox({ host, folderId, onClose }: { host?: Host; folderId?: number | null; onClose(): void }) {
  const { tree, creds } = useEnv();
  const [v, setV] = useState({ name: host?.name ?? "", address: host?.address ?? "", protocol: host?.protocol ?? "ssh", port: String(host?.port ?? 22), folderId: String(host?.folderId ?? folderId ?? ""), credentialId: String(host?.credentialId ?? "") });
  const [legacy, setLegacy] = useState(host?.legacy ?? false); const [err, setErr] = useState("");
  const set = (k: keyof typeof v) => (e: { target: { value: string } }) => setV((o) => ({ ...o, [k]: e.target.value, ...(k === "protocol" && ["22", "23"].includes(o.port) ? { port: e.target.value === "ssh" ? "22" : "23" } : {}) }));
  return <Modal title={host ? "Editar host" : "Novo host"} onClose={onClose}><form onSubmit={async (e) => { e.preventDefault(); const port = Number(v.port); if (!Number.isInteger(port) || port < 1 || port > 65535) return setErr("a porta vai de 1 a 65535");
    try { await call("host_save", { host: { id: host?.id ?? null, name: v.name, address: v.address, port, protocol: v.protocol, folderId: v.folderId ? Number(v.folderId) : null, credentialId: v.credentialId ? Number(v.credentialId) : null, legacy } }); onClose(); } catch (x) { setErr(msg(x)); } }}>
    <Field label="IP ou endereço"><input autoFocus value={v.address} onChange={set("address")} spellCheck={false} /></Field>
    <Field label="Nome" hint="Em branco, o TFT SSH Client usa o nome que o equipamento mostrar."><input value={v.name} onChange={set("name")} /></Field>
    <div className="row"><Field label="Protocolo"><select value={v.protocol} onChange={set("protocol")}><option value="ssh">SSH</option><option value="telnet">Telnet</option></select></Field><Field label="Porta"><input inputMode="numeric" value={v.port} onChange={set("port")} /></Field></div>
    <Field label="Pasta"><select value={v.folderId} onChange={set("folderId")}><option value="">Sem pasta</option>{paths(tree.folders).map(([id, p]) => <option key={id} value={id}>{p}</option>)}</select></Field>
    <Field label="Login"><select value={v.credentialId} onChange={set("credentialId")}><option value="">Perguntar ao conectar</option>{creds.credentials.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}</select></Field>
    {v.protocol === "ssh" && <Check on={legacy} set={setLegacy}>Aceitar algoritmos antigos e fracos (só para equipamento que não dá para atualizar)</Check>}
    {err && <p className="error" role="alert">{err}</p>}<footer><button type="button" onClick={onClose}>Cancelar</button><button className="primary">Salvar</button></footer></form></Modal>;
}
export function paths(f: Folder[]): [number, string][] {
  const m = new Map(f.map((x) => [x.id, x]));
  const p = (x: Folder): string => (x.parentId && m.get(x.parentId) ? p(m.get(x.parentId)!) + " / " : "") + x.name;
  return f.map((x) => [x.id, p(x)] as [number, string]).sort((a, b) => a[1].localeCompare(b[1], "pt-BR"));
}
const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
type Drag = { kind: "folder" | "host"; id: number };

export function Sidebar({ open }: { open(s: Spec): void }) {
  const env = useEnv(); const { tree, show, toast } = env; const close = () => show(null);
  const [q, setQ] = useState(""); const [shut, setShut] = useState<Set<number>>(() => new Set(JSON.parse(localStorage.getItem("shut") ?? "[]")));
  const [menu, setMenu] = useState<{ x: number; y: number; items: MenuItem[] } | null>(null); const [sel, setSel] = useState(""); const [over, setOver] = useState("");
  const drag = useRef<Drag | null>(null); const file = useRef<HTMLInputElement>(null);
  const run = (p: Promise<unknown>) => p.catch((x) => toast(msg(x), true));
  const toggle = (id: number) => setShut((o) => { const n = new Set(o); n.has(id) ? n.delete(id) : n.add(id); localStorage.setItem("shut", JSON.stringify([...n])); return n; });
  const connect = (h: Host) => open({ kind: h.protocol, address: h.address, port: h.port });
  const net = (command: string) => open({ kind: "net", command });
  const byPath = useMemo(() => new Map(paths(tree.folders)), [tree]);
  const found = useMemo(() => { const w = plain(q).split(/\s+/).filter(Boolean); return w.length ? tree.hosts.filter((h) => { const t = plain(`${label(h)} ${h.address} ${h.folderId ? byPath.get(h.folderId) : ""}`); return w.every((x) => t.includes(x)); }) : null; }, [q, tree]);
  const recent = useMemo(() => tree.hosts.filter((h) => h.lastUsedAt).sort((a, b) => b.lastUsedAt! - a.lastUsedAt!).slice(0, 5), [tree]);

  const hostMenu = (h: Host, inFolder?: number): MenuItem[] => [
    { label: "Conectar", run: () => connect(h) },
    { label: "Abrir em nova janela", run: () => run(call("window_open", { query: `kind=${h.protocol}&address=${encodeURIComponent(h.address)}&port=${h.port}` })) }, "-",
    { label: "Ping contínuo", run: () => net(`ping ${h.address} -t`) }, { label: "Tracert", run: () => net(`tracert ${h.address}`) }, { label: "MTR", run: () => net(`mtr ${h.address}`) }, { label: `Testar porta ${h.port}`, run: () => net(`porta ${h.address} ${h.port}`) }, "-",
    { label: "Editar…", run: () => show(<HostBox host={h} onClose={close} />) }, { label: "Renomear (F2)", run: () => rename(h) },
    { label: "Histórico de sessões…", run: () => show(<HistoryBox host={h} onClose={close} />) },
    inFolder ? { label: "Remover atalho", run: () => run(call("shortcut", { folderId: inFolder, hostId: h.id, add: false })) }
      : { label: "Criar atalho em outra pasta…", off: !tree.folders.length, run: () => show(<Ask title="Atalho em outra pasta" ok="Criar atalho" onClose={close} fields={[{ name: "f", label: "Pasta", value: String(paths(tree.folders)[0]?.[0] ?? ""), options: paths(tree.folders).map(([i, p]) => [String(i), p]) }]} run={(v) => call("shortcut", { folderId: Number(v.f), hostId: h.id, add: true })} />) }, "-",
    { label: "Apagar…", danger: true, run: () => show(<Ask title={`Apagar ${label(h)}?`} danger ok="Apagar" onClose={close} text={<p>O histórico guardado deste equipamento é apagado junto. O login salvo continua em Credenciais.</p>} run={() => call("host_delete", { id: h.id })} />) },
  ];
  const rename = (h: Host) => show(<Ask title="Renomear host" ok="Salvar" onClose={close} fields={[{ name: "n", label: "Nome", value: label(h) }]} run={(v) => call("host_name", { id: h.id, name: v.n })} />);
  const folder = (parentId: number | null, f?: Folder) => show(<Ask title={f ? "Renomear pasta" : parentId ? "Nova subpasta" : "Nova pasta"} ok="Salvar" onClose={close} fields={[{ name: "n", label: "Nome", value: f?.name }]} run={(v) => call("folder_save", { id: f?.id ?? null, name: v.n, parentId })} />);
  const folderMenu = (f: Folder): MenuItem[] => [{ label: "Novo host aqui…", run: () => show(<HostBox folderId={f.id} onClose={close} />) }, { label: "Nova subpasta…", run: () => folder(f.id) }, { label: "Renomear (F2)", run: () => folder(f.parentId, f) }, "-", { label: "Apagar pasta", danger: true, run: () => run(call("folder_delete", { id: f.id })) }];

  const kids = (p: number | null) => ({ f: tree.folders.filter((x) => x.parentId === p), h: tree.hosts.filter((x) => x.folderId === p), s: tree.shortcuts.filter((x) => x.folderId === p).map((x) => tree.hosts.find((h) => h.id === x.hostId)!).filter(Boolean) });
  /** Solta antes de `before`, ou no fim da pasta. */
  const drop = (parentId: number | null, before?: Drag) => (e: DragEvent) => {
    e.preventDefault(); e.stopPropagation(); setOver(""); const d = drag.current; drag.current = null;
    if (!d || (before && before.kind === d.kind && before.id === d.id) || (d.kind === "folder" && d.id === parentId)) return;
    const k = kids(parentId); let list: Drag[] = (d.kind === "folder" ? k.f : k.h).filter((x) => x.id !== d.id).map((x) => ({ kind: d.kind, id: x.id }));
    const i = before?.kind === d.kind ? list.findIndex((x) => x.id === before.id) : -1; list = i < 0 ? [...list, d] : [...list.slice(0, i), d, ...list.slice(i)];
    run(call("reorder", { parentId, items: list }));
  };
  const dnd = (key: string, d: Drag | null, onDrop: (e: DragEvent) => void) => ({ draggable: !!d, onDragStart: (e: DragEvent) => { e.stopPropagation(); drag.current = d; e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", ""); }, onDragOver: (e: DragEvent) => { if (drag.current) { e.preventDefault(); e.stopPropagation(); setOver(key); } }, onDragEnd: () => { drag.current = null; setOver(""); }, onDrop });
  const cls = (key: string) => "item" + (sel === key ? " sel" : "") + (over === key ? " over" : "");

  const hostRow = (h: Host, depth: number, key: string, sc?: number, extra?: ReactNode) => <button key={key} role="treeitem" className={cls(key)} style={{ paddingLeft: 10 + depth * 14 }} title={`${at(h.address, h.port, h.protocol)}\nDuplo clique conecta`} {...dnd(key, sc || extra ? null : { kind: "host", id: h.id }, drop(h.folderId, { kind: "host", id: h.id }))}
    onClick={() => setSel(key)} onDoubleClick={() => connect(h)} onContextMenu={(e) => { e.preventDefault(); setSel(key); setMenu({ x: e.clientX, y: e.clientY, items: hostMenu(h, sc) }); }} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); connect(h); } if (e.key === "F2") rename(h); }}>
    <i className={"dot " + h.protocol} /><span className="name">{label(h)}</span>{sc && <em>atalho</em>}{h.legacy && <em>antigo</em>}{extra ?? (label(h) !== h.address && <small>{h.address}</small>)}</button>;
  const folderRow = (f: Folder, depth: number): ReactNode => { const key = `f${f.id}`, k = kids(f.id), isOpen = !shut.has(f.id); return <div key={key} role="group">
    <button role="treeitem" aria-expanded={isOpen} className={cls(key) + " folder"} style={{ paddingLeft: 10 + depth * 14 }} {...dnd(key, { kind: "folder", id: f.id }, drop(f.id))} onClick={() => { setSel(key); toggle(f.id); }} onContextMenu={(e) => { e.preventDefault(); setSel(key); setMenu({ x: e.clientX, y: e.clientY, items: folderMenu(f) }); }} onKeyDown={(e) => { if (e.key === "F2") folder(f.parentId, f); }}><i className="tri">{isOpen ? "▾" : "▸"}</i><span className="name">{f.name}</span><small>{k.h.length + k.s.length || ""}</small></button>
    {isOpen && <>{k.f.map((x) => folderRow(x, depth + 1))}{k.h.map((h) => hostRow(h, depth + 1, `h${h.id}`))}{k.s.map((h) => hostRow(h, depth + 1, `s${f.id}-${h.id}`, f.id))}</>}</div>; };
  const root = kids(null);

  const pick = async (f: File) => {
    const data = [...new Uint8Array(await f.arrayBuffer())];
    const preview = async (password: string | null): Promise<void> => {
      const p = await call<{ items: Item[]; errors: string[] }>("import_preview", { data, password });
      setTimeout(() => show(<Ask title="Importar sessões" ok={`Importar ${p.items.length}`} onClose={close} run={async () => { if (!p.items.length) throw "não há nada para importar neste arquivo"; const r = await call<{ created: number; existing: number }>("import_apply", { items: p.items }); toast(`${r.created} importada(s), ${r.existing} já existia(m).`); }}
        text={<><p>{p.items.length} sessão(ões) encontradas. Host já cadastrado fica como está.</p>{p.errors.length > 0 && <details open><summary>{p.errors.length} linha(s) ficam de fora</summary><ul>{p.errors.slice(0, 50).map((x, i) => <li key={i}>{x}</li>)}</ul></details>}</>} />), 0);
    };
    try { await preview(null); } catch (x) { if (msg(x) !== "SENHA") return toast(msg(x), true); show(<Ask title="Arquivo protegido" ok="Abrir" onClose={close} fields={[{ name: "p", label: "Senha do arquivo", type: "password" }]} run={(v) => preview(v.p)} />); }
  };
  const more: MenuItem[] = [
    { label: "Importar (CSV, MobaXterm ou TFT SSH Client)…", run: () => file.current!.click() },
    { label: "Exportar sessões…", off: !tree.hosts.length, run: () => show(<Ask title="Exportar sessões" ok="Exportar" onClose={close} text={<p>Gera um arquivo criptografado em Downloads com hosts e pastas. Usuários e senhas não vão.</p>} fields={[{ name: "p", label: "Senha do arquivo", type: "password", hint: "Pelo menos 12 caracteres." }, { name: "r", label: "Repita a senha", type: "password" }]} run={async (v) => { if (v.p !== v.r) throw "as duas senhas não são iguais"; toast(`Salvo em ${await call<string>("export_hosts", { password: v.p })}`); }} />) },
    { label: "Adicionar roteadores públicos", run: () => run(call("public_routers").then(() => toast("Pasta “Roteadores públicos” pronta: acesso por Telnet para ver a internet de fora."))) },
  ];
  return <aside style={{ width: env.prefs.sidebar }}>
    <div className="side-top"><input type="search" placeholder="Buscar host, IP ou pasta" aria-label="Buscar nas sessões" value={q} onChange={(e) => setQ(e.target.value)} /></div>
    <div className="side-tools"><button onClick={() => show(<HostBox onClose={close} />)}>+ Host</button><button onClick={() => folder(null)}>+ Pasta</button><button aria-label="Mais opções" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.left, y: r.bottom + 4, items: more }); }}>Mais ▾</button><input ref={file} type="file" hidden accept=".csv,.txt,.mxtsessions,.tftssh,.sonda" onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) pick(f); }} /></div>
    <div className={"tree" + (over === "root" ? " over" : "")} role="tree" {...dnd("root", null, drop(null))}>
      {found ? (found.length ? found.slice(0, 200).map((h) => hostRow(h, 0, `q${h.id}`)) : <p className="empty">Nada encontrado.</p>) : <>
        {recent.length > 0 && <><h3>Recentes</h3>{recent.map((h) => hostRow(h, 0, `r${h.id}`, undefined, <small>{when(h.lastUsedAt!).slice(0, 5)}</small>))}</>}
        <h3>Sessões</h3>
        {root.f.map((f) => folderRow(f, 0))}{root.h.map((h) => hostRow(h, 0, `h${h.id}`))}
        {!tree.hosts.length && !tree.folders.length && <p className="empty">Digite um IP na barra de cima para conectar. O host aparece aqui sozinho.</p>}</>}
    </div>{menu && <Menu {...menu} onClose={() => setMenu(null)} />}</aside>;
}
