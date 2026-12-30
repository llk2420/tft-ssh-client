//! Sessões abertas. Cada uma recebe `Input` e devolve `Event`.
use crate::{db::{CredentialInput, Host, Store}, history::Recorder, watch::{Act, Watch}, Res};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex}};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum State {
    HostKey { address: String, port: u16, algorithm: String, fingerprint: String, previous: Option<String> },
    Login { reason: Option<String>, telnet: bool },
    Connected { host_id: Option<i64> },
    Name { name: String, saved: Option<String> },
    Notice { text: String },
    Recording { on: bool },
    Error { kind: String, message: String },
    Exit { message: String, lost: bool },
}
#[derive(Clone, Debug)]
pub enum Event { Output(Vec<u8>), State(State) }
pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Login {
    pub credential_id: Option<i64>, pub username: String, pub password: Option<String>, pub key_path: Option<String>,
    pub passphrase: Option<String>, pub enable: Option<String>, pub save_as: Option<String>, pub remember: bool,
}
#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Answer { HostKey { accept: bool }, Login { login: Login }, Cancel }
#[derive(Debug)]
pub enum Input { Data(Vec<u8>), Text(String), Resize(u16, u16), Answer(Answer), Record(bool), Break, Close }

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Target { pub address: String, pub port: u16, #[serde(default)] pub legacy: Option<bool>, #[serde(default)] pub replace_equipment: bool, pub cols: u16, pub rows: u16 }

#[derive(Clone)]
pub struct Ctx { pub store: Arc<Store>, pub history_dir: PathBuf }

#[derive(Default)]
pub struct Sessions { next: AtomicU64, map: Arc<Mutex<HashMap<u64, UnboundedSender<Input>>>> }
impl Sessions {
    pub fn open(&self) -> (u64, UnboundedReceiver<Input>, Done) {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = unbounded_channel();
        self.map.lock().unwrap().insert(id, tx);
        (id, rx, Done(id, self.map.clone()))
    }
    pub fn count(&self) -> usize { self.map.lock().unwrap().len() }
    pub fn close_all(&self) { for t in self.map.lock().unwrap().values() { let _ = t.send(Input::Close); } }
    pub fn send(&self, id: u64, i: Input) -> Res<()> {
        self.map.lock().unwrap().get(&id).and_then(|t| t.send(i).ok()).ok_or("sessão encerrada".into())
    }
}
/// Tira a sessão da lista quando ela termina, inclusive em caso de erro.
pub struct Done(u64, Arc<Mutex<HashMap<u64, UnboundedSender<Input>>>>);
impl Drop for Done { fn drop(&mut self) { self.1.lock().unwrap_or_else(|p| p.into_inner()).remove(&self.0); } }

/// Login já com as senhas buscadas no cofre.
#[derive(Clone, Default)]
pub struct Resolved { pub cred: Option<i64>, pub user: String, pub password: Option<String>, pub key_path: Option<String>, pub passphrase: Option<String>, pub enable: Option<String>, pub after: Option<String>, pub remember: bool, pub save_as: Option<String> }
impl Ctx {
    pub fn saved(&self, id: i64) -> Res<Resolved> {
        let i = self.store.credential_input(id)?;
        Ok(Resolved { cred: Some(id), user: i.username, password: i.password, key_path: i.key_path, passphrase: i.passphrase, enable: i.enable, after: i.after_login, remember: false, save_as: None })
    }
    pub fn resolve(&self, l: Login) -> Res<Resolved> {
        if let Some(id) = l.credential_id { return Ok(Resolved { remember: l.remember, ..self.saved(id)? }); }
        if l.username.trim().is_empty() { return Err("informe o usuário".into()); }
        let some = |s: Option<String>| s.filter(|s| !s.is_empty());
        Ok(Resolved { cred: None, user: l.username.trim().into(), password: some(l.password), key_path: some(l.key_path), passphrase: some(l.passphrase), enable: some(l.enable), after: None, remember: l.remember, save_as: some(l.save_as) })
    }
    /// Só depois que o equipamento aceitou o login: salva e lembra neste host.
    pub fn remember(&self, host: &Host, r: &Resolved, telnet: bool) -> Res<()> {
        let id = match (&r.save_as, r.cred) {
            (Some(name), None) => Some(self.store.credential_save(None, &CredentialInput { name: name.clone(), username: r.user.clone(), telnet, key_path: r.key_path.clone(), password: r.password.clone(), passphrase: r.passphrase.clone(), enable: r.enable.clone(), ..Default::default() })?),
            (_, c) => c,
        };
        if let Some(id) = id { if r.remember || r.save_as.is_some() { self.store.host_set_credential(host.id, Some(id))?; } }
        Ok(())
    }
}

/// Parte comum de SSH e Telnet depois de conectado: saída, histórico e automações.
pub struct Live { pub ctx: Ctx, pub sink: Sink, pub host: Option<Host>, pub watch: Watch, rec: Option<Recorder> }
impl Live {
    pub fn new(ctx: Ctx, sink: Sink, host: Option<Host>, watch: Watch) -> Self {
        let mut l = Live { ctx, sink, host, watch, rec: None };
        if l.host.as_ref().is_some_and(|h| h.history) { l.record(true); }
        l
    }
    pub fn state(&self, s: State) { (self.sink)(Event::State(s)); }
    pub fn record(&mut self, on: bool) {
        self.rec = None;
        if let (true, Some(h)) = (on, &self.host) {
            match Recorder::start(self.ctx.store.clone(), &self.ctx.history_dir, h.id) { Ok(r) => self.rec = Some(r), Err(x) => self.state(State::Notice { text: format!("histórico desligado: {x}") }) }
        }
        self.state(State::Recording { on: self.rec.is_some() });
    }
    /// Entrega a saída e devolve o que deve ser enviado ao equipamento, e se é preciso pedir login.
    pub fn output(&mut self, data: Vec<u8>) -> Vec<Act> {
        if let Some(r) = &mut self.rec { r.write(&data); }
        let acts = self.watch.feed(&data);
        (self.sink)(Event::Output(data));
        self.handle(acts)
    }
    pub fn handle(&mut self, acts: Vec<Act>) -> Vec<Act> {
        acts.into_iter().filter(|a| match a {
            Act::Name(n) => {
                if let Some(h) = &mut self.host {
                    let _ = self.ctx.store.host_set_name(h.id, if h.name.is_none() { Some(n) } else { None }, Some(n));
                    let saved = h.name.clone().filter(|s| !s.eq_ignore_ascii_case(n));
                    if h.name.is_none() { h.name = Some(n.clone()); }
                    self.state(State::Name { name: n.clone(), saved });
                }
                false
            }
            Act::Notice(t) => { self.state(State::Notice { text: t.clone() }); false }
            _ => true,
        }).collect()
    }
}
