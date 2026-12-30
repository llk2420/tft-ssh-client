import { Update } from "./UpdateBox";
import { useEffect, useMemo, useState } from "react";
import { call, label, type Credential, type HistoryEntry, type Host } from "./api";
import { FIELDS, fieldsOf, fill, search, VENDORS, type Entry, type Vendor } from "./library";
import { TERM_THEMES, type Prefs } from "./themes";
import { Ask, Check, Field, Modal, msg, useEnv, when } from "./ui";

export function LibraryBox({ vendor, insert, onClose }: { vendor: Vendor | null; insert(t: string): void; onClose(): void }) {
  const [v, setV] = useState<Vendor>(vendor ?? "ios"); const [q, setQ] = useState(""); const [e, setE] = useState<Entry | null>(null); const [f, setF] = useState<Record<string, string>>({});
  const list = useMemo(() => search(q, v), [q, v]); const cur = e && e.cmd[v] ? e : null; const c = cur?.cmd[v] ?? ""; const need = fieldsOf(c); const ready = need.every((n) => f[n]?.trim());
  const go = () => { if (cur && ready) { onClose(); insert(fill(c, f)); } };
  return <Modal title="Biblioteca de comandos" wide onClose={onClose}>
    <div className="row"><input autoFocus type="search" placeholder="O que você quer ver? Ex.: sinal, bgp, mac" value={q} onChange={(x) => setQ(x.target.value)} aria-label="Buscar comando" /><select value={v} onChange={(x) => setV(x.target.value as Vendor)} aria-label="Fabricante">{Object.entries(VENDORS).map(([k, n]) => <option key={k} value={k}>{n}</option>)}</select></div>
    {!vendor && <p className="hint">Não reconheci o fabricante desta aba: escolha na lista.</p>}
    <div className="split"><div className="list">{list.map((x, i) => <div key={x.title}>{x.group !== list[i - 1]?.group && <h3>{x.group}</h3>}<button className={"item" + (cur === x ? " sel" : "")} onClick={() => setE(x)}>{x.title}</button></div>)}{!list.length && <p className="empty">Nada encontrado para este fabricante.</p>}</div>
      <form className="detail" onSubmit={(x) => { x.preventDefault(); go(); }}>{cur ? <><h2>{cur.title}</h2><p>{cur.help}</p>{need.map((n) => <Field key={n} label={FIELDS[n][0]}><input placeholder={FIELDS[n][1]} value={f[n] ?? ""} spellCheck={false} onChange={(x) => setF({ ...f, [n]: x.target.value })} /></Field>)}
        <code className="cmd">{c.replace(/\{(\w+)\}/g, (_, k) => f[k]?.trim() || `‹${FIELDS[k][0]}›`)}</code><p className="hint">O comando é escrito no terminal sem Enter: você confere e executa.</p><footer><button className="primary" disabled={!ready}>Inserir no terminal</button></footer></> : <p className="empty">Escolha uma consulta. Todas só leem, nenhuma altera o equipamento.</p>}</form></div></Modal>;
}

export function HistoryBox({ host, onClose, onRecord }: { host: Host; onClose(): void; onRecord?(on: boolean): void }) {
  const env = useEnv(); const [list, setList] = useState<HistoryEntry[] | null>(null); const [open, setOpen] = useState<{ e: HistoryEntry; text: string } | null>(null);
  const [q, setQ] = useState(""); const [time, setTime] = useState(true); const [on, setOn] = useState(host.history); const [err, setErr] = useState("");
  const load = () => call<HistoryEntry[]>("history_list", { hostId: host.id }).then(setList).catch((x) => setErr(msg(x)));
  useEffect(() => { load(); }, []);
  const lines = useMemo(() => { const w = q.toLowerCase(); return (open?.text ?? "").split("\n").filter(Boolean).map((l) => { const i = l.indexOf("\t"); return [Number(l.slice(0, i)), l.slice(i + 1)] as const; }).filter(([, t]) => !w || t.toLowerCase().includes(w)); }, [open, q]);
  return <Modal title={`Histórico de ${label(host)}`} wide onClose={onClose}>
    <Check on={on} set={async (v) => { try { await call("host_history", { id: host.id, on: v }); setOn(v); onRecord?.(v); } catch (x) { setErr(msg(x)); } }}>Guardar o que aparece no terminal deste equipamento</Check>
    <p className="hint">Fica só neste computador, criptografado, por 30 dias. Se uma senha aparecer na tela, ela fica no histórico.</p>{err && <p className="error">{err}</p>}
    <div className="split"><div className="list">{list?.map((e) => <button key={e.id} className={"item" + (open?.e.id === e.id ? " sel" : "")} onClick={() => call<string>("history_read", { id: e.id }).then((text) => setOpen({ e, text })).catch((x) => setErr(msg(x)))}><span className="name">{when(e.startedAt)}</span><small>{Math.max(1, Math.round(e.bytes / 1024))} KB</small></button>)}{list && !list.length && <p className="empty">Nenhuma sessão guardada.</p>}</div>
      <div className="detail">{open ? <><div className="row"><input type="search" placeholder="Mostrar só linhas com…" value={q} onChange={(e) => setQ(e.target.value)} /><Check on={time} set={setTime}>Horário</Check><button className="danger" onClick={async () => { try { await call("history_delete", { id: open.e.id }); setOpen(null); load(); } catch (x) { env.toast(msg(x), true); } }}>Apagar</button></div>
        <pre className="transcript">{lines.slice(-20000).map(([t, l]) => (time && t ? `${new Date(t * 1000).toLocaleTimeString("pt-BR")}  ` : "") + l).join("\n") || "Nada aqui."}</pre></> : <p className="empty">Escolha uma sessão para ler.</p>}</div></div></Modal>;
}

function CredForm({ c, groupId, done }: { c?: Credential; groupId?: number | null; done(): void }) {
  const { creds } = useEnv();
  const [v, setV] = useState({ name: c?.name ?? "", username: c?.username ?? "", password: "", enable: "", afterLogin: c?.afterLogin ?? "", keyPath: c?.keyPath ?? "", passphrase: "", groupId: String(c?.groupId ?? groupId ?? "") });
  const [telnet, setTelnet] = useState(c?.telnet ?? false); const [err, setErr] = useState(""); const [clear, setClear] = useState(false);
  const f = (n: keyof typeof v, l: string, type = "text", hint?: string, ph?: string) => <Field label={l} hint={hint}><input type={type} value={v[n]} placeholder={ph} autoComplete="off" spellCheck={false} onChange={(e) => setV({ ...v, [n]: e.target.value })} /></Field>;
  return <form className="detail" onSubmit={async (e) => { e.preventDefault(); try { await call("credential_save", { id: c?.id ?? null, input: { name: v.name, username: v.username, telnet, afterLogin: v.afterLogin || null, keyPath: v.keyPath || null, groupId: v.groupId ? Number(v.groupId) : null, password: v.password || null, passphrase: v.passphrase || null, enable: clear ? "" : v.enable || null } }); done(); } catch (x) { setErr(msg(x)); } }}>
    <h2>{c ? `Editar ${c.name}` : "Novo login"}</h2>{f("name", "Nome do login", "text", undefined, "Ex.: NOC Cisco")}{f("username", "Usuário")}{f("password", "Senha", "password", c?.hasPassword ? "Em branco mantém a senha salva." : undefined)}
    {f("enable", "Senha do enable (opcional)", "password", c?.hasEnable ? "Em branco mantém a senha salva." : undefined)}{c?.hasEnable && <Check on={clear} set={setClear}>Apagar a senha do enable salva</Check>}
    {f("afterLogin", "Comando depois de entrar (opcional)", "text", "Só leitura, como show run ou terminal length 0.")}
    <Field label="Grupo"><select value={v.groupId} onChange={(e) => setV({ ...v, groupId: e.target.value })}><option value="">Sem grupo</option>{creds.groups.map((g) => <option key={g.id} value={g.id}>{g.name}</option>)}</select></Field>
    <details open={!!c?.keyPath}><summary>Entrar com chave SSH</summary>{f("keyPath", "Caminho da chave privada", "text", "O TFT SSH Client guarda só o caminho.")}{f("passphrase", "Senha da chave", "password")}</details>
    <Check on={telnet} set={setTelnet}>Usar também no Telnet (a senha passa legível pela rede)</Check>
    {err && <p className="error" role="alert">{err}</p>}<footer><button type="button" onClick={done}>Cancelar</button><button className="primary">Salvar</button></footer></form>;
}
function Creds() {
  const env = useEnv(); const { creds, toast } = env; const [edit, setEdit] = useState<Credential | "new" | null>(null); const [ask, setAsk] = useState<React.ReactNode>(null); const [pick, setPick] = useState<Set<number>>(new Set());
  const [file, setFile] = useState<number[] | null>(null);
  if (edit) return <CredForm c={edit === "new" ? undefined : edit} done={() => setEdit(null)} />;
  const shut = () => setAsk(null); const groups = [...creds.groups.map((g) => ({ ...g, id: g.id as number | null })), { id: null, name: "Sem grupo" }];
  return <div><p className="hint">As senhas ficam no Cofre do Windows, nunca em arquivo.</p>
    <div className="row tools"><button className="primary" onClick={() => setEdit("new")}>+ Novo login</button><button onClick={() => setAsk(<Ask title="Novo grupo" ok="Criar" onClose={shut} fields={[{ name: "n", label: "Nome" }]} run={(v) => call("group_save", { id: null, name: v.n })} />)}>+ Grupo</button>
      <button disabled={!pick.size} onClick={() => setAsk(<Ask title={`Exportar ${pick.size} login(s)`} ok="Exportar" onClose={shut} text={<p>O arquivo leva as senhas, criptografadas com a senha que você escolher. Envie a senha por outro caminho.</p>} fields={[{ name: "p", label: "Senha do arquivo", type: "password", hint: "Pelo menos 12 caracteres." }, { name: "r", label: "Repita a senha", type: "password" }]} run={async (v) => { if (v.p !== v.r) throw "as duas senhas não são iguais"; toast(`Salvo em ${await call<string>("export_credentials", { ids: [...pick], password: v.p })}`); setPick(new Set()); }} />)}>Exportar marcados</button>
      <label className="button">Importar<input type="file" hidden accept=".tftcred,.sondacred" onChange={async (e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) setFile([...new Uint8Array(await f.arrayBuffer())]); }} /></label></div>
    {groups.map((g) => { const l = creds.credentials.filter((c) => c.groupId === g.id); return (l.length > 0 || g.id !== null) && <section key={g.id ?? 0}><h3>{g.name}{g.id !== null && <><button className="link" onClick={() => setAsk(<Ask title="Renomear grupo" ok="Salvar" onClose={shut} fields={[{ name: "n", label: "Nome", value: g.name }]} run={(v) => call("group_save", { id: g.id, name: v.n })} />)}>renomear</button><button className="link" onClick={() => setAsk(<Ask title={`Apagar o grupo ${g.name}?`} danger ok="Apagar grupo" onClose={shut} text={<p>Os logins dele continuam salvos, sem grupo.</p>} run={() => call("group_delete", { id: g.id })} />)}>apagar</button></>}</h3>
      {l.map((c) => <div className="cred" key={c.id}><input type="checkbox" aria-label={`Marcar ${c.name}`} checked={pick.has(c.id)} onChange={() => setPick((o) => { const n = new Set(o); n.has(c.id) ? n.delete(c.id) : n.add(c.id); return n; })} /><div className="grow"><b>{c.name}</b> <span>{c.username}{c.keyPath ? ", chave SSH" : c.hasPassword ? "" : ", sem senha salva"}{c.telnet ? ", Telnet" : ""}</span><small>{c.hosts ? `Usado por ${c.hosts} host(s)` : "Nenhum host usa"}{c.afterLogin && ` · depois de entrar: ${c.afterLogin}`}</small></div>
        <button onClick={() => setEdit(c)}>Editar</button><button onClick={() => setAsk(<Ask title={`Copiar ${c.name}`} ok="Copiar" onClose={shut} text={<p>A cópia tem o mesmo usuário e as mesmas senhas, mas é independente.</p>} fields={[{ name: "n", label: "Nome da cópia", value: `${c.name} (cópia)` }, { name: "g", label: "Grupo", value: String(c.groupId ?? ""), options: [["", "Sem grupo"], ...creds.groups.map((g) => [String(g.id), g.name] as [string, string])] }]} run={(v) => call("credential_copy", { id: c.id, name: v.n, groupId: v.g ? Number(v.g) : null })} />)}>Copiar</button>
        <button className="bad" onClick={() => setAsk(<Ask title={`Apagar ${c.name}?`} danger ok="Apagar" onClose={shut} text={<p>A senha sai do Cofre do Windows.{c.hosts > 0 && ` ${c.hosts} host(s) vão voltar a pedir login.`}</p>} run={() => call("credential_delete", { id: c.id })} />)}>Apagar</button></div>)}{!l.length && <p className="empty">Vazio.</p>}</section>; })}
    {!creds.credentials.length && <p className="empty">Nenhum login salvo ainda.</p>}{ask}
    {file && <Ask title="Importar logins" ok="Importar" onClose={() => setFile(null)} fields={[{ name: "p", label: "Senha do arquivo", type: "password" }]} run={async (v) => { const n = await call<number>("import_credentials", { data: file, password: v.p }); toast(`${n} login(s) importado(s).`); }} />}</div>;
}
export function SettingsBox({ onClose }: { onClose(): void }) {
  const { prefs, setPrefs } = useEnv(); const [tab, setTab] = useState<"cred" | "term" | "update">("cred");
  return <Modal title="Configurações" wide onClose={onClose}><div className="seg"><button className={tab === "cred" ? "on" : ""} onClick={() => setTab("cred")}>Credenciais</button><button className={tab === "term" ? "on" : ""} onClick={() => setTab("term")}>Aparência e terminal</button><button className={tab === "update" ? "on" : ""} onClick={() => setTab("update")}>Atualização</button></div>
    <div className="scroll">{tab === "cred" ? <Creds /> : tab === "update" ? <Update /> : <>
      <div className="row"><Field label="Tema da janela"><select value={prefs.ui} onChange={(e) => setPrefs({ ui: e.target.value as Prefs["ui"] })}><option value="escuro">Escuro</option><option value="petroleo">Petróleo</option><option value="grafite">Grafite</option><option value="claro">Claro</option></select></Field>
        <Field label="Tema do terminal"><select value={prefs.term} onChange={(e) => setPrefs({ term: e.target.value })}>{Object.entries(TERM_THEMES).map(([k, [n]]) => <option key={k} value={k}>{n}</option>)}</select></Field>
        <Field label="Tamanho da letra"><select value={prefs.font} onChange={(e) => setPrefs({ font: Number(e.target.value) })}>{Array.from({ length: 19 }, (_, i) => i + 9).map((n) => <option key={n}>{n}</option>)}</select></Field></div>
      <Check on={prefs.colors} set={(colors) => setPrefs({ colors })}>Destacar IPs, interfaces, up e down em equipamentos sem cor própria</Check>
      <Check on={prefs.confirmPaste} set={(confirmPaste) => setPrefs({ confirmPaste })}>Confirmar antes de colar várias linhas com o botão direito (o Ctrl+V cola direto)</Check>
      <h3>Atalhos</h3><dl><dt>Ctrl+Shift+N</dt><dd>Terminal de rede</dd><dt>Ctrl+Shift+T</dt><dd>PowerShell</dd><dt>Ctrl+Shift+K</dt><dd>Biblioteca de comandos</dd><dt>Ctrl+F</dt><dd>Buscar no terminal</dd><dt>Ctrl+Tab</dt><dd>Próxima aba</dd><dt>Ctrl+Shift+W</dt><dd>Fechar aba</dd><dt>Ctrl+roda do mouse</dt><dd>Tamanho da letra só nesta aba</dd></dl></>}</div></Modal>;
}
