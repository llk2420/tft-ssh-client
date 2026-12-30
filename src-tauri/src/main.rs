#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use serde::{Deserialize, Serialize};
use sonda_core::{db::*, e, history, import, local, net, now, serial, session::*, ssh, telnet, update, Res};
use std::{fs, path::PathBuf, sync::{atomic::{AtomicBool, AtomicU32, Ordering}, Arc, Mutex}};
use tauri::{ipc::{Channel, InvokeResponseBody}, AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

struct App { ctx: Ctx, sessions: Sessions, owners: Mutex<Vec<(String, u64)>>, windows: AtomicU32, updating: AtomicBool }
type S<'a> = State<'a, App>;
type Out = Channel<InvokeResponseBody>;

/// Texto vai em bytes; o resto em JSON.
fn sink(ch: Out) -> Sink {
    Arc::new(move |ev| { let _ = ch.send(match ev {
        Event::Output(d) => InvokeResponseBody::Raw(d),
        Event::State(s) => InvokeResponseBody::Json(serde_json::to_string(&s).unwrap_or_default()),
    }); })
}
/// Avisa as outras janelas que a lista mudou.
fn changed(a: &AppHandle) { let _ = a.emit("changed", ()); }

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Open { Ssh(Target), Telnet(Target), Serial(serial::Config), Local { shell: String, cols: u16, rows: u16 }, Net { command: Option<String>, cols: u16, rows: u16 } }

#[tauri::command(async)]
fn session_open(w: WebviewWindow, s: S, open: Open, out: Out) -> Res<u64> {
    let (id, rx, done) = s.sessions.open();
    let sk = sink(out);
    s.owners.lock().unwrap().push((w.label().into(), id));
    match open {
        Open::Ssh(t) => { tauri::async_runtime::spawn(ssh::run(s.ctx.clone(), t, rx, sk, done)); }
        Open::Telnet(t) => { tauri::async_runtime::spawn(telnet::run(s.ctx.clone(), t, rx, sk, done)); }
        Open::Serial(c) => serial::start(c, rx, sk, done),
        Open::Local { shell, cols, rows } => local::start(&shell, cols, rows, rx, sk, done)?,
        Open::Net { command, cols, rows } => net::start(command, cols, rows, rx, sk, done),
    }
    Ok(id)
}
#[tauri::command(async)]
fn session_write(s: S, id: u64, data: String) -> Res<()> { s.sessions.send(id, Input::Data(data.into_bytes())) }
/// Texto enviado pelo programa (backup): não conta como digitação.
#[tauri::command(async)]
fn session_send(s: S, id: u64, data: String) -> Res<()> { s.sessions.send(id, Input::Text(data)) }
#[tauri::command(async)]
fn session_resize(s: S, id: u64, cols: u16, rows: u16) -> Res<()> { s.sessions.send(id, Input::Resize(cols.max(2), rows.max(2))) }
#[tauri::command(async)]
fn session_answer(s: S, id: u64, answer: Answer) -> Res<()> { s.sessions.send(id, Input::Answer(answer)) }
#[tauri::command(async)]
fn session_record(s: S, id: u64, on: bool) -> Res<()> { s.sessions.send(id, Input::Record(on)) }
/// Sinal Break da porta serial: entra no ROMMON e em recuperação de senha.
#[tauri::command(async)]
fn session_break(s: S, id: u64) -> Res<()> { s.sessions.send(id, Input::Break) }
#[tauri::command(async)]
fn serial_ports() -> Vec<serial::Port> { serial::ports() }
#[tauri::command(async)]
fn session_close(s: S, id: u64) -> Res<()> { s.owners.lock().unwrap().retain(|o| o.1 != id); s.sessions.send(id, Input::Close) }
/// Digita uma senha salva no terminal sem que ela passe pela tela.
#[tauri::command(async)]
fn session_send_secret(s: S, id: u64, credential_id: i64, field: String) -> Res<()> {
    let c = s.ctx.store.credential(credential_id)?;
    let v = match field.as_str() { "username" => Some(c.username.clone()), "password" | "enable" => s.ctx.store.secret(&c, &field)?, _ => None }.ok_or("esse login não tem essa senha salva")?;
    s.sessions.send(id, Input::Data(format!("{v}\r").into_bytes()))
}

#[tauri::command(async)]
fn tree(s: S) -> Res<Tree> { s.ctx.store.tree() }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HostInput { id: Option<i64>, address: String, port: u16, protocol: String, name: Option<String>, folder_id: Option<i64>, credential_id: Option<i64>, legacy: bool }
#[tauri::command(async)]
fn host_save(a: AppHandle, s: S, host: HostInput) -> Res<i64> {
    let st = &s.ctx.store;
    let id = st.host_save(host.id, &host.address, host.port, &host.protocol, host.name.as_deref(), host.folder_id, host.credential_id)?;
    st.host_set(id, "legacy", host.legacy)?;
    changed(&a);
    Ok(id)
}
#[tauri::command(async)]
fn host_name(a: AppHandle, s: S, id: i64, name: String) -> Res<()> { s.ctx.store.host_set_name(id, Some(&name), None)?; changed(&a); Ok(()) }
#[tauri::command(async)]
fn host_delete(a: AppHandle, s: S, id: i64) -> Res<()> { let f = s.ctx.store.host_delete(id)?; history::remove(&s.ctx.history_dir, &f); changed(&a); Ok(()) }
#[tauri::command(async)]
fn host_history(a: AppHandle, s: S, id: i64, on: bool) -> Res<()> { s.ctx.store.host_set(id, "history", on)?; changed(&a); Ok(()) }
#[tauri::command(async)]
fn folder_save(a: AppHandle, s: S, id: Option<i64>, name: String, parent_id: Option<i64>) -> Res<i64> { let r = s.ctx.store.folder_save(id, &name, parent_id)?; changed(&a); Ok(r) }
#[tauri::command(async)]
fn folder_delete(a: AppHandle, s: S, id: i64) -> Res<()> { s.ctx.store.folder_delete(id)?; changed(&a); Ok(()) }
#[tauri::command(async)]
fn reorder(a: AppHandle, s: S, parent_id: Option<i64>, items: Vec<OrderItem>) -> Res<()> { s.ctx.store.reorder(parent_id, &items)?; changed(&a); Ok(()) }
#[tauri::command(async)]
fn shortcut(a: AppHandle, s: S, folder_id: i64, host_id: i64, add: bool) -> Res<()> { s.ctx.store.shortcut(folder_id, host_id, add)?; changed(&a); Ok(()) }
/// Route servers abertos ao público, para ver a internet de fora.
#[tauri::command(async)]
fn public_routers(a: AppHandle, s: S) -> Res<()> {
    let st = &s.ctx.store;
    let name = "Roteadores públicos";
    let f = match st.tree()?.folders.into_iter().find(|f| f.name == name && f.parent_id.is_none()) { Some(f) => f.id, None => st.folder_save(None, name, None)? };
    for (addr, n) in [("route-views.routeviews.org", "RouteViews (usuário rviews)"), ("route-server.ip.att.net", "AT&T (usuário rviews)"), ("route-server.he.net", "Hurricane Electric")] {
        match st.find_host(addr, 23, "telnet")? { Some(h) => { if h.folder_id != Some(f) { st.shortcut(f, h.id, true)?; } } None => { st.host_save(None, addr, 23, "telnet", Some(n), Some(f), None)?; } }
    }
    changed(&a);
    Ok(())
}

#[derive(Serialize)]
struct Creds { credentials: Vec<Credential>, groups: Vec<Group> }
#[tauri::command(async)]
fn credentials(s: S) -> Res<Creds> { Ok(Creds { credentials: s.ctx.store.credentials()?, groups: s.ctx.store.groups()? }) }
#[tauri::command(async)]
fn credential_save(a: AppHandle, s: S, id: Option<i64>, input: CredentialInput) -> Res<i64> { let r = s.ctx.store.credential_save(id, &input)?; changed(&a); Ok(r) }
#[tauri::command(async)]
fn credential_copy(a: AppHandle, s: S, id: i64, name: String, group_id: Option<i64>) -> Res<i64> {
    let i = CredentialInput { name, group_id, ..s.ctx.store.credential_input(id)? };
    let r = s.ctx.store.credential_save(None, &i)?;
    changed(&a);
    Ok(r)
}
#[tauri::command(async)]
fn credential_delete(a: AppHandle, s: S, id: i64) -> Res<()> { s.ctx.store.credential_delete(id)?; changed(&a); Ok(()) }
#[tauri::command(async)]
fn group_save(a: AppHandle, s: S, id: Option<i64>, name: String) -> Res<i64> { let r = s.ctx.store.group_save(id, &name)?; changed(&a); Ok(r) }
#[tauri::command(async)]
fn group_delete(a: AppHandle, s: S, id: i64) -> Res<()> { s.ctx.store.group_delete(id)?; changed(&a); Ok(()) }
#[tauri::command(async)]
fn key_files(a: AppHandle) -> Vec<String> {
    let Ok(d) = a.path().home_dir().map(|h| h.join(".ssh")) else { return vec![] };
    let mut v: Vec<String> = fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path())
        .filter(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() < 64 * 1024) && fs::read_to_string(p).is_ok_and(|t| t.contains("PRIVATE KEY-----") || t.starts_with("PuTTY-User-Key-File-")))
        .map(|p| p.display().to_string()).collect();
    v.sort();
    v
}

/// Nunca sobrescreve: põe um número no nome.
fn write_new(dir: PathBuf, name: &str, ext: &str, data: &[u8]) -> Res<String> {
    use std::io::Write;
    fs::create_dir_all(&dir).map_err(e)?;
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || "-_. ".contains(c) { c } else { '_' }).take(80).collect();
    for i in 1..1000 {
        let p = dir.join(if i == 1 { format!("{clean}.{ext}") } else { format!("{clean} ({i}).{ext}") });
        match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => { f.write_all(data).map_err(e)?; return Ok(p.display().to_string()); }
            Err(x) if x.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(x) => return Err(format!("não foi possível gravar o arquivo: {x}")),
        }
    }
    Err("não foi possível gravar o arquivo".into())
}
fn downloads(a: &AppHandle) -> Res<PathBuf> { a.path().download_dir().map_err(|_| "pasta Downloads não encontrada".into()) }
#[tauri::command(async)]
fn import_preview(data: Vec<u8>, password: Option<String>) -> Res<import::Parsed> { import::parse(&data, password.as_deref()) }
#[tauri::command(async)]
fn import_apply(a: AppHandle, s: S, items: Vec<import::Item>) -> Res<import::Applied> { let r = import::apply(&s.ctx.store, &items); changed(&a); r }
#[tauri::command(async)]
fn export_hosts(a: AppHandle, s: S, password: String) -> Res<String> { write_new(downloads(&a)?, "tft-ssh-sessoes", "tftssh", &import::export(&s.ctx.store, &password)?) }
#[tauri::command(async)]
fn export_credentials(a: AppHandle, s: S, ids: Vec<i64>, password: String) -> Res<String> { write_new(downloads(&a)?, "tft-ssh-credenciais", "tftcred", &import::export_credentials(&s.ctx.store, &ids, &password)?) }
#[tauri::command(async)]
fn import_credentials(a: AppHandle, s: S, data: Vec<u8>, password: String) -> Res<usize> { let r = import::import_credentials(&s.ctx.store, &data, &password); changed(&a); r }
#[tauri::command(async)]
fn backup_save(a: AppHandle, name: String, stamp: String, content: String) -> Res<String> {
    let d = a.path().document_dir().map_err(|_| "pasta Documentos não encontrada".to_string())?.join("TFT SSH Client").join("Backups");
    write_new(d, &format!("{name} {stamp}"), "txt", content.as_bytes())
}

#[tauri::command(async)]
fn history_list(s: S, host_id: i64) -> Res<Vec<history::Entry>> { history::list(&s.ctx.store, host_id) }
#[tauri::command(async)]
fn history_read(s: S, id: i64) -> Res<String> { history::read(&s.ctx.store, &s.ctx.history_dir, id) }
#[tauri::command(async)]
fn history_delete(s: S, id: i64) -> Res<()> { history::delete(&s.ctx.store, &s.ctx.history_dir, id) }

#[tauri::command]
async fn window_open(a: AppHandle, query: String) -> Res<()> {
    if !query.chars().all(|c| c.is_ascii_alphanumeric() || "=&.-_:%".contains(c)) { return Err("destino inválido".into()); }
    let n = a.state::<App>().windows.fetch_add(1, Ordering::Relaxed);
    WebviewWindowBuilder::new(&a, format!("w-{}-{n}", now()), WebviewUrl::App(format!("index.html?{query}").into())).title("Twenty-four Twenty SSH Client").inner_size(1100.0, 720.0).disable_drag_drop_handler().enable_clipboard_access().build().map_err(|_| "não foi possível abrir a janela".to_string())?;
    Ok(())
}
/// Site claude.ai em janela própria, sem acesso às funções do aplicativo.
#[tauri::command]
async fn claude_open(a: AppHandle) -> Res<()> {
    if let Some(w) = a.get_webview_window("claude") { let _ = w.unminimize(); return w.set_focus().map_err(e); }
    WebviewWindowBuilder::new(&a, "claude", WebviewUrl::External("https://claude.ai/new".parse().unwrap())).title("Claude").inner_size(560.0, 800.0).build().map_err(|_| "não foi possível abrir a janela".to_string())?;
    Ok(())
}

fn source(token: Option<String>) -> Res<update::Source> {
    // só na compilação de teste dá para apontar para outro endereço
    let base = if cfg!(debug_assertions) { std::env::var("SONDA_ATUALIZACAO").ok() } else { None };
    update::Source::new(base.as_deref().unwrap_or(update::SOURCE), token)
}
/// A versão portátil não tem o desinstalador ao lado.
fn portable() -> bool { !std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("desinstalar.exe").exists())).unwrap_or(false) }
#[derive(Serialize)]
struct UpdateInfo { version: &'static str, token: bool, portable: bool, sessions: usize }
#[tauri::command(async)]
fn update_info(s: S) -> UpdateInfo { UpdateInfo { version: env!("CARGO_PKG_VERSION"), token: update::token().ok().flatten().is_some(), portable: portable(), sessions: s.sessions.count() } }
#[derive(Serialize)]
struct UpdateFound { newer: bool, manifest: update::Manifest }
/// Com `token`, testa o código novo e só guarda se ele funcionar.
#[tauri::command(async)]
fn update_check(token: Option<String>) -> Res<UpdateFound> {
    let new = token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let manifest = source(match &new { Some(t) => Some(t.clone()), None => update::token()? })?.manifest()?;
    if let Some(t) = &new { update::set_token(Some(t))?; }
    Ok(UpdateFound { newer: update::newer(&manifest.versao, env!("CARGO_PKG_VERSION")), manifest })
}
#[tauri::command(async)]
fn update_forget() -> Res<()> { update::set_token(None) }
#[tauri::command(async)]
fn update_token_page() -> Res<()> {
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", update::TOKEN_PAGE]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(update::TOKEN_PAGE).spawn();
    r.map(|_| ()).map_err(|_| "não foi possível abrir o navegador".into())
}
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> { fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); } }
/// Instalado: roda o instalador e fecha. Portátil: salva o zip em Downloads e devolve o caminho.
#[tauri::command(async)]
fn update_install(a: AppHandle, s: S, progress: Channel<u8>) -> Res<Option<String>> {
    if s.updating.swap(true, Ordering::SeqCst) { return Err("a atualização já está em andamento".into()); }
    let _busy = Busy(&s.updating);
    let src = source(update::token()?)?;
    let m = src.manifest()?;
    if !update::newer(&m.versao, env!("CARGO_PKG_VERSION")) { return Err("você já tem a versão mais nova".into()); }
    let portable = portable();
    let p = if portable { &m.portatil } else { &m.instalador };
    let last = std::cell::Cell::new(255);
    let data = src.download(p, |n, all| { let v = (n.min(all) * 100 / all) as u8; if v != last.replace(v) { let _ = progress.send(v); } })?;
    if portable { return write_new(downloads(&a)?, &format!("TFT SSH Client {}", m.versao), "zip", &data).map(Some); }
    let file = update::save_installer(&m.instalador.arquivo, &data)?;
    std::process::Command::new(&file).args(["/S", "/ATUALIZA"]).spawn().map_err(|_| "não foi possível abrir o instalador".to_string())?;
    s.sessions.close_all();
    std::thread::sleep(std::time::Duration::from_millis(500)); // tempo para o histórico terminar de gravar
    a.exit(0);
    Ok(None)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // SONDA_DADOS serve para testes; o normal é a pasta de dados do usuário
            let dir = match std::env::var_os("SONDA_DADOS") { Some(d) => PathBuf::from(d), None => app.path().app_local_data_dir()? };
            fs::create_dir_all(&dir)?;
            let store = Arc::new(Store::open(&dir.join("sonda.db")).map_err(|m| format!("banco de dados: {m}"))?);
            let ctx = Ctx { store, history_dir: dir.join("historico") };
            let _ = history::prune(&ctx.store, &ctx.history_dir);
            app.manage(App { ctx, sessions: Default::default(), owners: Default::default(), windows: Default::default(), updating: Default::default() });
            std::thread::spawn(|| update::clean(&std::env::temp_dir()));
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into())).title("Twenty-four Twenty SSH Client").inner_size(1280.0, 800.0).min_inner_size(760.0, 480.0).disable_drag_drop_handler().enable_clipboard_access().build()?;
            Ok(())
        })
        .on_window_event(|w, ev| if let tauri::WindowEvent::Destroyed = ev {
            let s = w.state::<App>();
            s.owners.lock().unwrap().retain(|(l, id)| if l == w.label() { let _ = s.sessions.send(*id, Input::Close); false } else { true });
        })
        .invoke_handler(tauri::generate_handler![session_open, session_write, session_send, session_resize, session_answer, session_record, session_close, session_break, serial_ports, session_send_secret,
            tree, host_save, host_name, host_delete, host_history, folder_save, folder_delete, reorder, shortcut, public_routers,
            credentials, credential_save, credential_copy, credential_delete, group_save, group_delete, key_files,
            import_preview, import_apply, export_hosts, export_credentials, import_credentials, backup_save, history_list, history_read, history_delete, window_open, claude_open, update_info, update_check, update_forget, update_token_page, update_install])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir o TFT SSH Client");
}
