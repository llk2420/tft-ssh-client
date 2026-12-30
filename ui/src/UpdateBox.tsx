import { Channel } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { call } from "./api";
import { Field, msg } from "./ui";

interface Info { version: string; token: boolean; portable: boolean; sessions: number }
interface Package { bytes: number }
interface Found { newer: boolean; manifest: { versao: string; data: string; novidades: string[]; instalador: Package; portatil: Package } }
const mb = (n: number) => `${(n / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} MB`;

export function Update() {
  const [info, setInfo] = useState<Info | null>(null); const [found, setFound] = useState<Found | null>(null);
  const [busy, setBusy] = useState(false); const [pct, setPct] = useState<number | null>(null); const [saved, setSaved] = useState("");
  const [err, setErr] = useState(""); const [ask, setAsk] = useState<"" | "PRIVADO" | "TOKEN">(""); const [code, setCode] = useState("");
  const load = () => call<Info>("update_info").then(setInfo).catch((x) => setErr(msg(x)));
  useEffect(() => { load(); }, []);
  const fail = (x: unknown) => { const m = msg(x); if (m === "PRIVADO" || m === "TOKEN") { setAsk(m); setFound(null); } else setErr(m); };
  const check = async (token: string | null) => { setBusy(true); setErr(""); setFound(null); setSaved(""); try { setFound(await call<Found>("update_check", { token })); setAsk(""); setCode(""); } catch (x) { fail(x); } await load(); setBusy(false); };
  const install = async () => { setBusy(true); setErr(""); setPct(0); const progress = new Channel<number>(); progress.onmessage = setPct; try { const p = await call<string | null>("update_install", { progress }); if (p) setSaved(p); } catch (x) { fail(x); } setPct(null); setBusy(false); };
  const pack = found && (info?.portable ? found.manifest.portatil : found.manifest.instalador);
  return <div className="update"><div className="row tools"><p className="grow">Versão instalada: <b>{info?.version ?? "…"}</b></p><button className={found?.newer || ask ? "" : "primary"} disabled={busy} onClick={() => check(null)}>{busy && pct === null ? "Verificando…" : "Verificar atualização"}</button></div>
    {err && <p className="error" role="alert">{err}</p>}
    {found && !found.newer && <p role="status">Você já tem a versão mais nova.</p>}
    {found?.newer && pack && <section className="card"><h2>Versão {found.manifest.versao} disponível</h2>
      {found.manifest.novidades.length > 0 && <ul>{found.manifest.novidades.map((n, i) => <li key={i}>{n}</li>)}</ul>}
      {saved ? <p role="status">Arquivo salvo em <b>{saved}</b>. Feche o programa, extraia o zip e use a pasta nova.</p> : pct !== null ? <><progress max={100} value={pct} aria-label="Download" /><p role="status">{pct < 100 ? `Baixando… ${pct}%` : "Conferindo e instalando…"}</p></> : <>
        <p className="hint">{info?.portable ? "Esta é a versão portátil: o zip novo vai para a pasta Downloads." : `O programa fecha, atualiza e abre de novo. Hosts e senhas continuam salvos.${info?.sessions ? ` ${info.sessions === 1 ? "A aba aberta será encerrada." : `As ${info.sessions} abas abertas serão encerradas.`}` : ""}`}</p>
        <button className="primary" disabled={busy} onClick={install}>{info?.portable ? "Baixar" : "Baixar e instalar"} ({mb(pack.bytes)})</button></>}</section>}
    {ask && <form className="card" onSubmit={(e) => { e.preventDefault(); if (code.trim()) check(code); }}><h2>Código de acesso do GitHub</h2>
      <p>{ask === "TOKEN" ? "O código de acesso está errado ou venceu. Crie outro e cole aqui." : info?.token || code ? "O código não tem acesso ao repositório tft-ssh-client. Confira a permissão ou crie outro." : "O repositório das atualizações é privado. Crie um código de acesso, só uma vez, para o programa conseguir ler as versões novas."}</p>
      <ol><li><button type="button" className="link" onClick={() => call("update_token_page").catch((x) => setErr(msg(x)))}>Abra a página do GitHub</button> e entre na sua conta.</li><li>Em <b>Repository access</b>, escolha <b>Only select repositories</b> e marque <b>tft-ssh-client</b>.</li><li>Em <b>Permissions</b>, deixe só <b>Contents</b> como <b>Read-only</b>.</li><li>Clique em <b>Generate token</b>, copie o código e cole abaixo.</li></ol>
      <Field label="Código de acesso" hint="Fica no Cofre do Windows."><input type="password" value={code} autoComplete="off" spellCheck={false} onChange={(e) => setCode(e.target.value)} /></Field>
      <button className="primary" disabled={busy || !code.trim()}>Salvar e verificar</button></form>}
    {info?.token && !ask && <p className="hint">Código de acesso do GitHub salvo no Cofre do Windows. <button className="link" onClick={() => call("update_forget").then(load).catch((x) => setErr(msg(x)))}>apagar</button></p>}</div>;
}
