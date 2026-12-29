use crate::{db::clean_address, history, session::*, watch::{Act, Watch}, Res};
use russh::{cipher, client, kex, keys::{Algorithm, HashAlg, PrivateKeyWithHashAlg}, mac, ChannelMsg, Disconnect, MethodKind, MethodSet, Preferred};
use russh::keys::PublicKeyOrCertificate;
use std::{borrow::Cow, sync::Arc, time::Duration};
use tokio::{net::TcpStream, sync::{mpsc::UnboundedReceiver, oneshot}, time::timeout};

type KeyInfo = (String, String); // algoritmo, impressão digital
struct Handler { sink: Sink, ask: Option<(oneshot::Sender<KeyInfo>, oneshot::Receiver<bool>)>, trusted: Option<String> }
impl client::Handler for Handler {
    type Error = russh::Error;
    async fn check_server_key(&mut self, k: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = k else { return Ok(false) };
        let fp = key.fingerprint(HashAlg::Sha256).to_string();
        if self.trusted.as_deref() == Some(&fp) { return Ok(true); }
        let Some((tx, rx)) = self.ask.take() else { return Ok(false) };
        if tx.send((key.algorithm().to_string(), fp)).is_err() { return Ok(false); }
        Ok(rx.await.unwrap_or(false))
    }
    async fn auth_banner(&mut self, banner: &str, _: &mut client::Session) -> Result<(), Self::Error> {
        (self.sink)(Event::Output(banner.replace("\r\n", "\n").replace('\n', "\r\n").into_bytes()));
        Ok(())
    }
}

fn config(legacy: bool) -> client::Config {
    let mut p = Preferred::DEFAULT;
    // grupos fixos grandes e ECDH: seguros, comuns em equipamento de rede
    let mut k: Vec<_> = p.kex.to_vec();
    k.splice(3..3, [kex::ECDH_SHA2_NISTP256, kex::ECDH_SHA2_NISTP384, kex::ECDH_SHA2_NISTP521]);
    k.extend([kex::DH_G16_SHA512, kex::DH_G18_SHA512]);
    let mut keys = p.key.to_vec();
    keys.retain(|a| !matches!(a, Algorithm::Rsa { hash: None }));
    if legacy {
        k.extend([kex::DH_G14_SHA1, kex::DH_GEX_SHA1, kex::DH_G1_SHA1]);
        keys.extend([Algorithm::Rsa { hash: None }, Algorithm::Dsa]);
        let mut c = p.cipher.to_vec();
        c.extend([cipher::AES_256_CBC, cipher::AES_192_CBC, cipher::AES_128_CBC, cipher::TRIPLE_DES_CBC]);
        p.cipher = Cow::Owned(c);
        let mut m = p.mac.to_vec();
        m.extend([mac::HMAC_SHA1_ETM, mac::HMAC_SHA1]);
        p.mac = Cow::Owned(m);
    }
    p.kex = Cow::Owned(k);
    p.key = Cow::Owned(keys);
    let mut c = client::Config::default();
    c.preferred = p;
    c.nodelay = true;
    c.keepalive_interval = Some(Duration::from_secs(30));
    c.keepalive_max = 4;
    c.gex = client::GexParams::new(if legacy { 1024 } else { 2048 }, 2048, 8192).unwrap_or_default();
    c
}

struct Fail(&'static str, String);
fn fail(k: &'static str, m: impl Into<String>) -> Fail { Fail(k, m.into()) }
fn ssh_fail(x: russh::Error) -> Fail {
    let d = format!("{x:?}");
    if d.contains("NoCommon") { return fail("algorithms", "o equipamento só aceita algoritmos que não estão ligados (provavelmente antigos)"); }
    match x {
        russh::Error::UnknownKey => fail("hostkey", "a chave do servidor não foi confirmada"),
        russh::Error::Disconnect | russh::Error::HUP => fail("closed", "o equipamento encerrou a conexão"),
        russh::Error::IO(i) => fail("closed", format!("a conexão caiu durante a negociação ({i})")),
        x => fail("protocol", format!("erro na negociação SSH: {x}")),
    }
}
pub async fn tcp(address: &str, port: u16) -> Result<TcpStream, (&'static str, String)> {
    match timeout(Duration::from_secs(12), TcpStream::connect((address, port))).await {
        Err(_) => Err(("timeout", format!("sem resposta de {address} na porta {port}"))),
        Ok(Ok(s)) => Ok(s),
        Ok(Err(x)) => Err(match x.kind() {
            std::io::ErrorKind::ConnectionRefused => ("refused", format!("{address} recusou a conexão na porta {port}")),
            std::io::ErrorKind::TimedOut => ("timeout", format!("sem resposta de {address} na porta {port}")),
            _ if x.raw_os_error().is_none() || matches!(x.raw_os_error(), Some(11001 | 11002 | 11004)) => ("dns", format!("não encontrei o endereço “{address}”")),
            _ => ("unreachable", format!("não foi possível alcançar {address}: {x}")),
        }),
    }
}

pub async fn run(ctx: Ctx, t: Target, rx: UnboundedReceiver<Input>, sink: Sink, done: Done) {
    let _done = done;
    if let Err(Fail(kind, message)) = go(ctx, t, rx, sink.clone()).await {
        if kind != "cancel" { sink(Event::State(State::Error { kind: kind.into(), message })); }
        else { sink(Event::State(State::Exit { message: "conexão cancelada".into(), lost: false })); }
    }
}
async fn answer(rx: &mut UnboundedReceiver<Input>, size: &mut (u16, u16)) -> Result<Answer, Fail> {
    let wait = async { loop { match rx.recv().await {
        None | Some(Input::Close) | Some(Input::Answer(Answer::Cancel)) => return Err(fail("cancel", "")),
        Some(Input::Answer(a)) => return Ok(a),
        Some(Input::Resize(c, r)) => *size = (c, r),
        _ => {}
    } } };
    timeout(Duration::from_secs(180), wait).await.map_err(|_| fail("timeout", "a pergunta expirou sem resposta"))?
}

async fn go(ctx: Ctx, t: Target, mut rx: UnboundedReceiver<Input>, sink: Sink) -> Result<(), Fail> {
    let state = |s| sink(Event::State(s));
    let address = clean_address(&t.address).map_err(|m| fail("address", m))?;
    let db = |m: String| fail("database", m);
    let mut size = (t.cols, t.rows);
    let host = ctx.store.find_host(&address, t.port, "ssh").map_err(db)?;
    let legacy = t.legacy.unwrap_or(host.as_ref().is_some_and(|h| h.legacy));
    let known = ctx.store.known_host(&address, t.port).map_err(db)?;

    let stream = tokio::select! { s = tcp(&address, t.port) => s.map_err(|(k, m)| fail(k, m))?, _ = closed(&mut rx, &mut size) => return Err(fail("cancel", "")) };
    let _ = stream.set_nodelay(true);
    let (ktx, mut krx) = oneshot::channel::<KeyInfo>();
    let (atx, arx) = oneshot::channel::<bool>();
    let h = Handler { sink: sink.clone(), ask: Some((ktx, arx)), trusted: known.as_ref().map(|k| k.fingerprint.clone()) };
    let mut conn = Box::pin(client::connect_stream(Arc::new(config(legacy)), stream, h));

    let mut accepted: Option<KeyInfo> = None;
    let mut pending = Some(atx);
    let mut handle = loop {
        tokio::select! {
            r = &mut conn => break r.map_err(ssh_fail)?,
            k = &mut krx, if accepted.is_none() && pending.is_some() => {
                let Ok(k) = k else { pending = None; continue };
                let previous = known.as_ref().map(|p| p.fingerprint.clone());
                if previous.is_some() && !t.replace_equipment {
                    return Err(fail("hostkey-changed", format!("a chave do servidor mudou.\nSalva: {}\nRecebida: {} ({})", previous.unwrap(), k.1, k.0)));
                }
                state(State::HostKey { address: address.clone(), port: t.port, algorithm: k.0.clone(), fingerprint: k.1.clone(), previous });
                let ok = matches!(answer(&mut rx, &mut size).await?, Answer::HostKey { accept: true });
                if let Some(a) = pending.take() { let _ = a.send(ok); }
                if !ok { return Err(fail("cancel", "")); }
                accepted = Some(k);
            }
            _ = tokio::time::sleep(Duration::from_secs(30)), if accepted.is_none() => return Err(fail("timeout", "o equipamento não concluiu a negociação SSH")),
            _ = closed(&mut rx, &mut size) => return Err(fail("cancel", "")),
        }
    };
    if let Some((alg, fp)) = &accepted {
        if known.is_some() { let files = ctx.store.forget_equipment(&address, t.port).map_err(db)?; history::remove(&ctx.history_dir, &files); }
        ctx.store.known_host_set(&address, t.port, alg, fp).map_err(db)?;
    }

    // login: o salvo neste host primeiro; se faltar ou for recusado, pergunta
    let host = ctx.store.find_host(&address, t.port, "ssh").map_err(db)?;
    let mut next = host.as_ref().and_then(|h| h.credential_id).and_then(|id| ctx.saved(id).ok());
    let mut reason = None;
    let login = loop {
        let r = match next.take() {
            Some(r) => r,
            None => {
                state(State::Login { reason: reason.take(), telnet: false });
                match answer(&mut rx, &mut size).await? { Answer::Login { login } => match ctx.resolve(login) { Ok(r) => r, Err(m) => { reason = Some(m); continue } }, _ => continue }
            }
        };
        match tokio::select! { a = auth(&mut handle, &r) => a, _ = closed(&mut rx, &mut size) => return Err(fail("cancel", "")) } {
            Ok(None) => break r,
            Ok(Some(why)) => reason = Some(why),
            Err(f) => return Err(f),
        }
        if handle.is_closed() { return Err(fail("auth", "usuário ou senha incorretos; o equipamento encerrou a conexão")); }
    };

    let host = ctx.store.host_touch(&address, t.port, "ssh").map_err(db)?;
    if t.legacy.is_some_and(|l| l != host.legacy) { ctx.store.host_set(host.id, "legacy", legacy).map_err(db)?; }
    if let Err(m) = ctx.remember(&host, &login, false) { state(State::Notice { text: format!("não deu para salvar o login: {m}") }); }

    let ch = handle.channel_open_session().await.map_err(|_| fail("shell", "o servidor recusou abrir o terminal"))?;
    let (mut read, write) = ch.split();
    let shell = |_| fail("shell", "o servidor recusou abrir o terminal");
    write.request_pty(false, "xterm-256color", size.0 as u32, size.1 as u32, 0, 0, &[]).await.map_err(shell)?;
    write.request_shell(false).await.map_err(shell)?;
    state(State::Connected { host_id: Some(host.id) });
    let mut live = Live::new(ctx, sink.clone(), Some(host), Watch::new(false, None, None, login.enable, login.after));

    let mut clean = false;
    // a entrada tem tarefa própria: colar muito texto não pode travar a leitura da saída
    let (wtx, mut wrx) = tokio::sync::mpsc::unbounded_channel::<Input>();
    let writer = tokio::spawn(async move { while let Some(i) = wrx.recv().await { let r = match i { Input::Data(d) => write.data_bytes(d).await, Input::Resize(c, r) => write.window_change(c as u32, r as u32, 0, 0).await, _ => Ok(()) }; if r.is_err() { break; } } });
    loop {
        tokio::select! {
            m = read.wait() => match m {
                Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => for a in live.output(data.to_vec()) { if let Act::Send(s) = a { let _ = wtx.send(Input::Data(format!("{s}\r").into_bytes())); } },
                Some(ChannelMsg::ExitStatus { .. }) | Some(ChannelMsg::ExitSignal { .. }) => clean = true,
                Some(ChannelMsg::Eof) => {}
                Some(ChannelMsg::Close) => { clean = true; break }
                None => break,
                _ => {}
            },
            i = rx.recv() => match i {
                Some(Input::Data(d)) => { live.watch.typed(); let _ = wtx.send(Input::Data(d)); }
                Some(Input::Text(s)) => { let _ = wtx.send(Input::Data(s.into_bytes())); }
                Some(r @ Input::Resize(..)) => { let _ = wtx.send(r); }
                Some(Input::Break) => {}
                Some(Input::Record(on)) => live.record(on),
                Some(Input::Answer(_)) => {}
                None | Some(Input::Close) => { let _ = timeout(Duration::from_secs(1), handle.disconnect(Disconnect::ByApplication, "", "")).await; clean = true; break }
            },
        }
    }
    writer.abort();
    drop(live);
    state(State::Exit { message: if clean { "sessão encerrada" } else { "conexão perdida" }.into(), lost: !clean });
    Ok(())
}
/// Só termina se a aba for fechada; guarda redimensionamentos que chegarem antes.
async fn closed(rx: &mut UnboundedReceiver<Input>, size: &mut (u16, u16)) {
    loop { match rx.recv().await { None | Some(Input::Close) | Some(Input::Answer(Answer::Cancel)) => return, Some(Input::Resize(c, r)) => *size = (c, r), _ => {} } }
}

/// `None` = entrou; `Some(motivo)` = recusado.
async fn auth(h: &mut client::Handle<Handler>, r: &Resolved) -> Result<Option<String>, Fail> {
    use client::AuthResult::*;
    let mut methods = match h.authenticate_none(&r.user).await.map_err(ssh_fail)? { Success => return Ok(None), Failure { remaining_methods, .. } => remaining_methods };
    let bad = || Ok(Some("usuário ou senha incorretos".to_string()));
    if let Some(path) = &r.key_path {
        let key = match load_key(path, r.passphrase.as_deref()) { Ok(k) => k, Err(m) => return Ok(Some(m)) };
        let hash = match h.best_supported_rsa_hash().await { Ok(Some(x)) => x, _ => Some(HashAlg::Sha256) };
        return match h.authenticate_publickey(&r.user, PrivateKeyWithHashAlg::new(Arc::new(key), hash)).await.map_err(ssh_fail)? {
            Success => Ok(None),
            Failure { remaining_methods, partial_success: true } if r.password.is_some() => password(h, r, remaining_methods).await,
            _ => Ok(Some("o equipamento não aceitou esta chave para este usuário".into())),
        };
    }
    if r.password.is_none() { return Ok(Some("este login não tem senha salva".into())); }
    if methods.is_empty() { methods = MethodSet::from(&[MethodKind::Password][..]); }
    match password(h, r, methods).await? { None => Ok(None), Some(m) if m.is_empty() => bad(), m => Ok(m) }
}
async fn password(h: &mut client::Handle<Handler>, r: &Resolved, m: MethodSet) -> Result<Option<String>, Fail> {
    let pw = r.password.clone().unwrap_or_default();
    // uma tentativa só por senha: cada erro conta no bloqueio do equipamento
    if m.contains(&MethodKind::Password) {
        return Ok(match h.authenticate_password(&r.user, pw).await.map_err(ssh_fail)? { client::AuthResult::Success => None, _ => Some(String::new()) });
    }
    if !m.contains(&MethodKind::KeyboardInteractive) { return Ok(Some("o equipamento não aceita login por senha; use uma chave SSH".into())); }
    use client::KeyboardInteractiveAuthResponse::*;
    let mut a = h.authenticate_keyboard_interactive_start(&r.user, None).await.map_err(ssh_fail)?;
    for _ in 0..6 {
        match a {
            Success => return Ok(None),
            Failure { .. } => return Ok(Some(String::new())),
            InfoRequest { prompts, .. } => a = h.authenticate_keyboard_interactive_respond(prompts.iter().map(|p| if p.echo { r.user.clone() } else { pw.clone() }).collect()).await.map_err(ssh_fail)?,
        }
    }
    Ok(Some(String::new()))
}
fn load_key(path: &str, pass: Option<&str>) -> Res<russh::keys::PrivateKey> {
    if path.starts_with("\\\\") { return Err("caminho de rede não é aceito para a chave".into()); }
    let t = std::fs::read_to_string(path).map_err(|_| "não foi possível abrir o arquivo da chave".to_string())?;
    if t.starts_with("ssh-") || t.starts_with("ecdsa-") { return Err("este arquivo é a chave pública; escolha o arquivo sem .pub".into()); }
    russh::keys::decode_secret_key(&t, pass).map_err(|_| if pass.is_some() { "chave inválida ou senha da chave incorreta" } else { "chave inválida ou protegida por senha: informe a senha da chave" }.into())
}
