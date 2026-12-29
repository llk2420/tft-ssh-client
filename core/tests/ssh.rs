//! Contra um sshd de verdade (SONDA_SSHD=porta,usuário,senha,chave). Sem a variável, não roda.
use sonda_core::{db::{CredentialInput, Store}, session::*, ssh};
use std::{sync::{Arc, Mutex}, time::Duration};

struct T { log: Arc<Mutex<Vec<Event>>>, s: Arc<Sessions>, id: u64 }
impl T {
    async fn open(ctx: &Ctx, port: u16, replace: bool, legacy: Option<bool>) -> T {
        let s = Arc::new(Sessions::default());
        let (id, rx, done) = s.open();
        let log: Arc<Mutex<Vec<Event>>> = Default::default();
        let l = log.clone();
        tokio::spawn(ssh::run(ctx.clone(), Target { address: "127.0.0.1".into(), port, legacy, replace_equipment: replace, cols: 100, rows: 30 }, rx, Arc::new(move |e| l.lock().unwrap().push(e)), done));
        T { log, s, id }
    }
    async fn wait(&self, what: &str, f: impl Fn(&State) -> bool) -> State {
        for _ in 0..200 {
            if let Some(s) = self.log.lock().unwrap().iter().find_map(|e| match e { Event::State(s) if f(s) => Some(s.clone()), _ => None }) { return s; }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("esperando {what}: {:?}", self.log.lock().unwrap());
    }
    async fn text(&self, what: &str) {
        for _ in 0..200 {
            let t: Vec<u8> = self.log.lock().unwrap().iter().filter_map(|e| if let Event::Output(d) = e { Some(d.clone()) } else { None }).flatten().collect();
            if String::from_utf8_lossy(&t).contains(what) { return; }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("esperando texto {what}");
    }
    fn send(&self, i: Input) { self.s.send(self.id, i).unwrap(); }
    fn clear(&self) { self.log.lock().unwrap().clear(); }
}
fn login(user: &str, pass: &str, save: Option<&str>) -> Input {
    Input::Answer(Answer::Login { login: Login { username: user.into(), password: Some(pass.into()), save_as: save.map(Into::into), ..Default::default() } })
}
fn is_login(s: &State) -> bool { matches!(s, State::Login { .. }) }

#[tokio::test(flavor = "multi_thread")]
async fn fluxo_completo() {
    let Ok(v) = std::env::var("SONDA_SSHD") else { eprintln!("SONDA_SSHD ausente: teste pulado"); return };
    let v: Vec<&str> = v.split(',').collect();
    let port: u16 = v[0].parse().unwrap();
    let ctx = Ctx { store: Arc::new(Store::memory()), history_dir: std::env::temp_dir().join("sonda-ssh-test") };

    // 1ª vez: confirma a chave, erra a senha, acerta e salva
    let t = T::open(&ctx, port, false, None).await;
    assert!(matches!(t.wait("chave", |s| matches!(s, State::HostKey { .. })).await, State::HostKey { previous: None, .. }));
    t.send(Input::Answer(Answer::HostKey { accept: true }));
    t.wait("login", is_login).await;
    t.clear();
    t.send(login(v[1], "errada", None));
    assert!(matches!(t.wait("recusa", is_login).await, State::Login { reason: Some(_), .. }));
    t.send(login(v[1], v[2], Some("teste")));
    t.wait("conectado", |s| matches!(s, State::Connected { .. })).await;
    t.send(Input::Data(b"stty size; echo fim-$((40+2))\r".to_vec()));
    t.text("30 100").await;
    t.text("fim-42").await;
    t.send(Input::Data(b"exit\r".to_vec()));
    assert!(matches!(t.wait("fim", |s| matches!(s, State::Exit { .. })).await, State::Exit { lost: false, .. }));

    // 2ª vez: entra sozinho
    let t = T::open(&ctx, port, false, None).await;
    t.wait("conectado sozinho", |s| matches!(s, State::Connected { .. })).await;
    assert!(!t.log.lock().unwrap().iter().any(|e| matches!(e, Event::State(State::HostKey { .. } | State::Login { .. }))));
    t.send(Input::Close);

    // chave trocada: bloqueia; só passa como outro equipamento, e aí o login salvo não vai junto
    ctx.store.known_host_set("127.0.0.1", port, "ssh-ed25519", "SHA256:outra").unwrap();
    let t = T::open(&ctx, port, false, None).await;
    assert!(matches!(t.wait("bloqueio", |s| matches!(s, State::Error { .. })).await, State::Error { kind, .. } if kind == "hostkey-changed"));
    let t = T::open(&ctx, port, true, None).await;
    t.wait("chave nova", |s| matches!(s, State::HostKey { previous: Some(_), .. })).await;
    t.send(Input::Answer(Answer::HostKey { accept: true }));
    t.wait("pede login", is_login).await;
    t.send(Input::Close);

    // chave SSH
    let id = ctx.store.credential_save(None, &CredentialInput { name: "chave".into(), username: v[1].into(), key_path: Some(v[3].into()), ..Default::default() }).unwrap();
    let h = ctx.store.find_host("127.0.0.1", port, "ssh").unwrap().unwrap();
    ctx.store.host_set_credential(h.id, Some(id)).unwrap();
    let t = T::open(&ctx, port, false, None).await;
    t.wait("conectado com chave", |s| matches!(s, State::Connected { .. })).await;
    t.send(Input::Close);
}

#[tokio::test(flavor = "multi_thread")]
async fn equipamento_antigo_so_com_legados() {
    let Ok(v) = std::env::var("SONDA_SSHD_OLD") else { return };
    let ctx = Ctx { store: Arc::new(Store::memory()), history_dir: std::env::temp_dir().join("sonda-ssh-test") };
    let port = v.parse().unwrap();
    let t = T::open(&ctx, port, false, None).await;
    assert!(matches!(t.wait("algoritmos", |s| matches!(s, State::Error { .. })).await, State::Error { kind, .. } if kind == "algorithms"));
    let t = T::open(&ctx, port, false, Some(true)).await;
    t.wait("chave com legados", |s| matches!(s, State::HostKey { .. })).await;
    t.send(Input::Close);
}
