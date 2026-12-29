use crate::{db::clean_address, session::*, ssh::tcp, watch::{Act, Watch}};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, sync::mpsc::UnboundedReceiver};

const IAC: u8 = 255; const DONT: u8 = 254; const DO: u8 = 253; const WONT: u8 = 252; const WILL: u8 = 251; const SB: u8 = 250; const SE: u8 = 240;
const ECHO: u8 = 1; const SGA: u8 = 3; const TTYPE: u8 = 24; const NAWS: u8 = 31;

/// Negociação do Telnet. Guarda o que ficou pela metade entre uma leitura e outra.
#[derive(Default)]
pub struct Proto { part: Vec<u8>, will: [bool; 2], echo: bool, sga: bool, cr: bool, pub size: (u16, u16) }
impl Proto {
    pub fn naws(&self) -> Vec<u8> {
        if !self.will[1] { return vec![]; }
        let mut v = vec![IAC, SB, NAWS];
        for b in self.size.0.to_be_bytes().into_iter().chain(self.size.1.to_be_bytes()) { v.push(b); if b == IAC { v.push(IAC); } }
        v.extend([IAC, SE]);
        v
    }
    /// Devolve (texto para o terminal, resposta para o equipamento).
    pub fn feed(&mut self, data: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let mut d = std::mem::take(&mut self.part);
        d.extend_from_slice(data);
        let (mut out, mut rep, mut i) = (vec![], vec![], 0);
        while i < d.len() {
            if d[i] != IAC {
                // CR NUL vira CR
                if !(d[i] == 0 && self.cr) { out.push(d[i]); }
                self.cr = d[i] == b'\r';
                i += 1;
                continue;
            }
            let Some(&c) = d.get(i + 1) else { break };
            match c {
                IAC => { out.push(IAC); i += 2; }
                WILL | WONT | DO | DONT => {
                    let Some(&o) = d.get(i + 2) else { break };
                    self.negotiate(c, o, &mut rep);
                    i += 3;
                }
                SB => {
                    let Some(end) = d[i + 2..].windows(2).position(|w| w == [IAC, SE]) else { if d.len() - i > 4096 { i += 2; continue; } break };
                    if d[i + 2..i + 2 + end] == [TTYPE, 1] { rep.extend([IAC, SB, TTYPE, 0]); rep.extend(b"XTERM-256COLOR"); rep.extend([IAC, SE]); }
                    i += end + 4;
                }
                _ => i += 2,
            }
        }
        self.part = d[i..].to_vec();
        (out, rep)
    }
    // só responde quando o estado muda, para não entrar em laço de negociação
    fn negotiate(&mut self, c: u8, o: u8, rep: &mut Vec<u8>) {
        match (c, o) {
            (WILL, ECHO) => if !self.echo { self.echo = true; rep.extend([IAC, DO, o]) },
            (WILL, SGA) => if !self.sga { self.sga = true; rep.extend([IAC, DO, o]) },
            (WILL, _) => rep.extend([IAC, DONT, o]),
            (WONT, ECHO) => if self.echo { self.echo = false; rep.extend([IAC, DONT, o]) },
            (WONT, SGA) => if self.sga { self.sga = false; rep.extend([IAC, DONT, o]) },
            (DO, TTYPE) => if !self.will[0] { self.will[0] = true; rep.extend([IAC, WILL, o]) },
            (DO, NAWS) => if !self.will[1] { self.will[1] = true; rep.extend([IAC, WILL, o]); rep.extend(self.naws()) },
            (DO, SGA) => rep.extend([IAC, WILL, o]),
            (DO, _) => rep.extend([IAC, WONT, o]),
            (DONT, TTYPE) => self.will[0] = false,
            (DONT, NAWS) => self.will[1] = false,
            _ => {}
        }
    }
}
fn escape(d: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(d.len());
    for (i, b) in d.iter().enumerate() {
        v.push(*b);
        if *b == IAC { v.push(IAC); }
        if *b == b'\r' && d.get(i + 1) != Some(&b'\n') { v.push(0); }
    }
    v
}

pub async fn run(ctx: Ctx, t: Target, mut rx: UnboundedReceiver<Input>, sink: Sink, done: Done) {
    let _done = done;
    let err = |k: &str, m: String| sink(Event::State(State::Error { kind: k.into(), message: m }));
    let address = match clean_address(&t.address) { Ok(a) => a, Err(m) => return err("address", m) };
    let mut p = Proto { size: (t.cols, t.rows), ..Default::default() };
    let conn = tcp(&address, t.port);
    tokio::pin!(conn);
    let stream = loop { tokio::select! {
        r = &mut conn => match r { Ok(s) => break s, Err((k, m)) => return err(k, m) },
        i = rx.recv() => match i { None | Some(Input::Close) => return, Some(Input::Resize(c, r)) => p.size = (c, r), _ => {} },
    } };
    let _ = stream.set_nodelay(true);
    let host = match ctx.store.host_touch(&address, t.port, "telnet") { Ok(h) => h, Err(m) => return err("database", m) };
    // no Telnet a senha passa legível: só entra sozinho com login liberado para isso
    let login = host.credential_id.and_then(|id| { let c = ctx.store.credential(id).ok()?; if c.telnet { ctx.saved(id).ok() } else { None } });
    let l = login.clone().unwrap_or_default();
    let mut pending: Option<Resolved> = None;
    sink(Event::State(State::Connected { host_id: Some(host.id) }));
    let mut live = Live::new(ctx, sink.clone(), Some(host), Watch::new(true, login.map(|l| l.user), l.password, l.enable, l.after));
    let (mut r, mut w) = stream.into_split();
    let (wtx, mut wrx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let writer = tokio::spawn(async move { while let Some(d) = wrx.recv().await { if w.write_all(&d).await.is_err() { break; } } });
    let mut buf = vec![0u8; 16 * 1024];
    let (mut lost, mut acts) = (false, vec![]);
    loop {
        for a in std::mem::take(&mut acts) { match a {
            Act::Send(s) => { let _ = wtx.send(escape(format!("{s}\r").as_bytes())); }
            Act::AskLogin(reason) => { pending = None; live.state(State::Login { reason, telnet: true }); }
            Act::LoggedIn => if let (Some(r), Some(h)) = (pending.take(), &live.host) { if let Err(m) = live.ctx.remember(h, &r, true) { live.state(State::Notice { text: format!("não deu para salvar o login: {m}") }); } },
            _ => {}
        } }
        tokio::select! {
            n = r.read(&mut buf) => match n {
                Ok(0) => break,
                Err(_) => { lost = true; break }
                Ok(n) => { let (out, rep) = p.feed(&buf[..n]); if !rep.is_empty() { let _ = wtx.send(rep); } if !out.is_empty() { acts = live.output(out); } }
            },
            i = rx.recv() => match i {
                Some(Input::Data(d)) => { live.watch.typed(); let _ = wtx.send(escape(&d)); }
                Some(Input::Text(s)) => { let _ = wtx.send(escape(s.as_bytes())); }
                Some(Input::Resize(c, r)) => { p.size = (c, r); let _ = wtx.send(p.naws()); }
                Some(Input::Break) => {}
                Some(Input::Record(on)) => live.record(on),
                Some(Input::Answer(Answer::Login { login })) => match live.ctx.resolve(login) {
                    Ok(r) => { let a = live.watch.set_login(r.user.clone(), r.password.clone(), r.enable.clone(), r.after.clone()); pending = Some(r); acts = live.handle(a); }
                    Err(m) => live.state(State::Login { reason: Some(m), telnet: true }),
                },
                Some(Input::Answer(_)) => live.watch.typed(),
                None | Some(Input::Close) => break,
            },
        }
    }
    writer.abort();
    drop(live);
    sink(Event::State(State::Exit { message: if lost { "conexão perdida" } else { "sessão encerrada" }.into(), lost }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negociacao_partida_e_sem_laco() {
        let mut p = Proto { size: (80, 24), ..Default::default() };
        let (o, r) = p.feed(&[b'a', IAC, WILL]);
        assert_eq!((o, r), (b"a".to_vec(), vec![]));
        assert_eq!(p.feed(&[ECHO, IAC, DO, NAWS]).1, [IAC, DO, ECHO, IAC, WILL, NAWS, IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE]);
        assert_eq!(p.feed(&[IAC, WILL, ECHO]).1, Vec::<u8>::new());
        assert_eq!(p.feed(&[IAC, IAC, b'\r', 0, b'x']).0, [IAC, b'\r', b'x']);
        assert_eq!(p.feed(&[IAC, DO, 99]).1, [IAC, WONT, 99]);
        assert_eq!(escape(b"a\r"), b"a\r\0");
    }
}
