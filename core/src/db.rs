//! Hosts, pastas, credenciais (sem senha) e chaves de servidor em SQLite.
use crate::{e, now, random_hex, vault, Res};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Mutex};

const SCHEMA: &str = "
CREATE TABLE folders (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
  parent_id INTEGER REFERENCES folders(id) ON DELETE RESTRICT, position INTEGER);
CREATE TABLE groups (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE COLLATE NOCASE);
CREATE TABLE credentials (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE COLLATE NOCASE, username TEXT NOT NULL,
  secret_ref TEXT NOT NULL UNIQUE, telnet INTEGER NOT NULL DEFAULT 0, after_login TEXT, key_path TEXT,
  group_id INTEGER REFERENCES groups(id) ON DELETE SET NULL);
CREATE TABLE hosts (
  id INTEGER PRIMARY KEY AUTOINCREMENT, address TEXT NOT NULL, port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
  protocol TEXT NOT NULL CHECK (protocol IN ('ssh','telnet')),
  credential_id INTEGER REFERENCES credentials(id) ON DELETE SET NULL,
  folder_id INTEGER REFERENCES folders(id) ON DELETE RESTRICT,
  name TEXT, detected_name TEXT, legacy INTEGER NOT NULL DEFAULT 0, history INTEGER NOT NULL DEFAULT 0,
  last_used_at INTEGER, position INTEGER, UNIQUE (address, port, protocol));
CREATE TABLE shortcuts (
  folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
  host_id INTEGER NOT NULL REFERENCES hosts(id) ON DELETE CASCADE, PRIMARY KEY (folder_id, host_id)) WITHOUT ROWID;
CREATE TABLE known_hosts (
  address TEXT NOT NULL, port INTEGER NOT NULL, algorithm TEXT NOT NULL, fingerprint TEXT NOT NULL,
  first_seen_at INTEGER NOT NULL, PRIMARY KEY (address, port));
CREATE TABLE history (
  id INTEGER PRIMARY KEY AUTOINCREMENT, host_id INTEGER NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
  file TEXT NOT NULL UNIQUE, started_at INTEGER NOT NULL, ended_at INTEGER NOT NULL, bytes INTEGER NOT NULL DEFAULT 0);
";

pub struct Store(pub Mutex<Connection>);

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Folder { pub id: i64, pub name: String, pub parent_id: Option<i64>, pub position: Option<i64> }

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    pub id: i64, pub address: String, pub port: u16, pub protocol: String, pub credential_id: Option<i64>,
    pub folder_id: Option<i64>, pub name: Option<String>, pub detected_name: Option<String>, pub legacy: bool,
    pub history: bool, pub last_used_at: Option<i64>, pub position: Option<i64>,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut { pub folder_id: i64, pub host_id: i64 }
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Group { pub id: i64, pub name: String }
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Credential {
    pub id: i64, pub name: String, pub username: String, #[serde(skip)] pub secret_ref: String, pub telnet: bool,
    pub after_login: Option<String>, pub key_path: Option<String>, pub group_id: Option<i64>,
    pub has_password: bool, pub has_enable: bool, pub hosts: i64,
}
/// Senha ausente = manter; texto vazio = apagar.
#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct CredentialInput {
    pub name: String, pub username: String, pub telnet: bool, pub after_login: Option<String>, pub key_path: Option<String>,
    pub group_id: Option<i64>, pub password: Option<String>, pub passphrase: Option<String>, pub enable: Option<String>,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tree { pub folders: Vec<Folder>, pub hosts: Vec<Host>, pub shortcuts: Vec<Shortcut> }
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OrderItem { pub kind: String, pub id: i64 }
#[derive(Clone, Debug)]
pub struct KnownHost { pub algorithm: String, pub fingerprint: String }

const HOST: &str = "SELECT id,address,port,protocol,credential_id,folder_id,name,detected_name,legacy,history,last_used_at,position FROM hosts";
fn host(r: &Row) -> rusqlite::Result<Host> {
    Ok(Host { id: r.get(0)?, address: r.get(1)?, port: r.get(2)?, protocol: r.get(3)?, credential_id: r.get(4)?,
        folder_id: r.get(5)?, name: r.get(6)?, detected_name: r.get(7)?, legacy: r.get(8)?, history: r.get(9)?,
        last_used_at: r.get(10)?, position: r.get(11)? })
}
const CRED: &str = "SELECT id,name,username,secret_ref,telnet,after_login,key_path,group_id,(SELECT COUNT(*) FROM hosts h WHERE h.credential_id=credentials.id) FROM credentials";
fn cred(r: &Row) -> rusqlite::Result<Credential> {
    Ok(Credential { id: r.get(0)?, name: r.get(1)?, username: r.get(2)?, secret_ref: r.get(3)?, telnet: r.get(4)?,
        after_login: r.get(5)?, key_path: r.get(6)?, group_id: r.get(7)?, hosts: r.get(8)?, has_password: false, has_enable: false })
}
fn unique(x: rusqlite::Error, msg: &str) -> String {
    if x.to_string().contains("UNIQUE") { msg.into() } else { e(x) }
}
pub fn clean_name(s: &str) -> Res<String> {
    let s: String = s.trim().chars().filter(|c| !c.is_control()).take(100).collect();
    if s.is_empty() { Err("informe um nome".into()) } else { Ok(s) }
}
pub fn clean_address(s: &str) -> Res<String> {
    let s = s.trim().trim_start_matches('[').trim_end_matches(']').to_lowercase();
    if s.is_empty() || s.len() > 253 || !s.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:%".contains(c)) || s.starts_with('-') {
        return Err("endereço inválido".into());
    }
    Ok(s)
}
/// Depois de entrar só vão comandos de leitura, numa linha só.
pub fn check_after_login(s: &str) -> Res<Option<String>> {
    let t = s.trim();
    if t.is_empty() { return Ok(None); }
    let first = t.split_whitespace().next().unwrap_or("").to_lowercase();
    let ok = ["show", "sh", "display", "dis", "export", "/export"].contains(&first.as_str())
        || ["terminal length", "terminal width", "screen-length", "disable clipaging", "set cli screen-length"].iter().any(|p| t.to_lowercase().starts_with(p));
    let sub = t.split('|').skip(1).all(|p| {
        let w = p.split_whitespace().next().unwrap_or("").to_lowercase();
        ["include", "i", "inc", "exclude", "begin", "section", "match", "except", "count", "display", "no-more"].contains(&w.as_str())
    });
    if !ok || !sub || t.len() > 200 || t.chars().any(|c| c.is_control() || c == ';' || c == '>') || t.contains("file=") {
        return Err("depois de entrar só é aceito um comando de leitura (show, display, export, terminal length)".into());
    }
    Ok(Some(t.into()))
}

impl Store {
    pub fn open(path: &Path) -> Res<Self> { Self::init(Connection::open(path).map_err(e)?) }
    pub fn memory() -> Self { Self::init(Connection::open_in_memory().unwrap()).unwrap() }
    fn init(c: Connection) -> Res<Self> {
        c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA journal_mode=WAL;").map_err(e)?;
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(e)?;
        match v {
            0 => c.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version=1; COMMIT;")).map_err(e)?,
            1 => {}
            _ => return Err("o banco foi criado por uma versão mais nova do TFT SSH Client".into()),
        }
        Ok(Store(Mutex::new(c)))
    }
    fn c(&self) -> std::sync::MutexGuard<'_, Connection> { self.0.lock().unwrap_or_else(|p| p.into_inner()) }
    fn run(&self, sql: &str, p: impl rusqlite::Params) -> Res<usize> { self.c().execute(sql, p).map_err(e) }

    pub fn tree(&self) -> Res<Tree> {
        let c = self.c();
        let folders = c.prepare("SELECT id,name,parent_id,position FROM folders ORDER BY position IS NULL,position,name COLLATE NOCASE").map_err(e)?
            .query_map([], |r| Ok(Folder { id: r.get(0)?, name: r.get(1)?, parent_id: r.get(2)?, position: r.get(3)? })).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        let hosts = c.prepare(&format!("{HOST} ORDER BY position IS NULL,position,COALESCE(name,address) COLLATE NOCASE")).map_err(e)?
            .query_map([], host).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        let shortcuts = c.prepare("SELECT folder_id,host_id FROM shortcuts").map_err(e)?
            .query_map([], |r| Ok(Shortcut { folder_id: r.get(0)?, host_id: r.get(1)? })).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        Ok(Tree { folders, hosts, shortcuts })
    }
    pub fn host(&self, id: i64) -> Res<Host> {
        self.c().query_row(&format!("{HOST} WHERE id=?1"), [id], host).optional().map_err(e)?.ok_or("host não encontrado".into())
    }
    pub fn find_host(&self, address: &str, port: u16, protocol: &str) -> Res<Option<Host>> {
        self.c().query_row(&format!("{HOST} WHERE address=?1 AND port=?2 AND protocol=?3"), params![address, port, protocol], host).optional().map_err(e)
    }
    pub fn host_save(&self, id: Option<i64>, address: &str, port: u16, protocol: &str, name: Option<&str>, folder: Option<i64>, credential: Option<i64>) -> Res<i64> {
        let address = clean_address(address)?;
        let name = name.map(str::trim).filter(|s| !s.is_empty()).map(clean_name).transpose()?;
        let dup = |x| unique(x, "esse host já está cadastrado");
        let c = self.c();
        match id {
            Some(id) => { c.execute("UPDATE hosts SET address=?1,port=?2,protocol=?3,name=?4,folder_id=?5,credential_id=?6 WHERE id=?7", params![address, port, protocol, name, folder, credential, id]).map_err(dup)?; Ok(id) }
            None => { c.execute("INSERT INTO hosts(address,port,protocol,name,folder_id,credential_id) VALUES(?1,?2,?3,?4,?5,?6)", params![address, port, protocol, name, folder, credential]).map_err(dup)?; Ok(c.last_insert_rowid()) }
        }
    }
    pub fn host_touch(&self, address: &str, port: u16, protocol: &str) -> Res<Host> {
        let id = match self.find_host(address, port, protocol)? { Some(h) => h.id, None => self.host_save(None, address, port, protocol, None, None, None)? };
        self.run("UPDATE hosts SET last_used_at=?1 WHERE id=?2", params![now(), id])?;
        self.host(id)
    }
    pub fn host_delete(&self, id: i64) -> Res<Vec<String>> {
        let files = self.history_files(id)?;
        self.run("DELETE FROM hosts WHERE id=?1", [id])?;
        Ok(files)
    }
    pub fn host_set(&self, id: i64, field: &str, on: bool) -> Res<()> {
        let sql = match field { "legacy" => "UPDATE hosts SET legacy=?1 WHERE id=?2", "history" => "UPDATE hosts SET history=?1 WHERE id=?2", _ => return Err("campo inválido".into()) };
        self.run(sql, params![on, id]).map(|_| ())
    }
    pub fn host_set_name(&self, id: i64, name: Option<&str>, detected: Option<&str>) -> Res<()> {
        if let Some(n) = name { self.run("UPDATE hosts SET name=?1 WHERE id=?2", params![clean_name(n)?, id])?; }
        if let Some(d) = detected { self.run("UPDATE hosts SET detected_name=?1 WHERE id=?2", params![clean_name(d)?, id])?; }
        Ok(())
    }
    pub fn host_set_credential(&self, id: i64, cred: Option<i64>) -> Res<()> { self.run("UPDATE hosts SET credential_id=?1 WHERE id=?2", params![cred, id]).map(|_| ()) }

    pub fn folder_save(&self, id: Option<i64>, name: &str, parent: Option<i64>) -> Res<i64> {
        let name = clean_name(name)?;
        if name.contains('/') { return Err("o nome da pasta não pode ter “/”".into()); }
        let c = self.c();
        let clash: Option<i64> = c.query_row("SELECT id FROM folders WHERE name=?1 COLLATE NOCASE AND parent_id IS ?2 AND id IS NOT ?3", params![name, parent, id], |r| r.get(0)).optional().map_err(e)?;
        if clash.is_some() { return Err("já existe uma pasta com esse nome aqui".into()); }
        match id {
            Some(id) => { c.execute("UPDATE folders SET name=?1 WHERE id=?2", params![name, id]).map_err(e)?; Ok(id) }
            None => { c.execute("INSERT INTO folders(name,parent_id) VALUES(?1,?2)", params![name, parent]).map_err(e)?; Ok(c.last_insert_rowid()) }
        }
    }
    pub fn folder_delete(&self, id: i64) -> Res<()> {
        self.run("DELETE FROM folders WHERE id=?1", [id]).map(|_| ()).map_err(|x| if x.contains("FOREIGN") { "a pasta não está vazia: mova ou apague o que tem dentro dela".into() } else { x })
    }
    /// Põe os itens nesta pasta, nesta ordem. Recusa pasta dentro dela mesma.
    pub fn reorder(&self, parent: Option<i64>, items: &[OrderItem]) -> Res<()> {
        let mut c = self.c();
        let t = c.transaction().map_err(e)?;
        for (i, it) in items.iter().enumerate() {
            if it.kind == "folder" {
                let mut up = parent;
                while let Some(p) = up {
                    if p == it.id { return Err("uma pasta não pode ir para dentro dela mesma".into()); }
                    up = t.query_row("SELECT parent_id FROM folders WHERE id=?1", [p], |r| r.get(0)).map_err(e)?;
                }
                t.execute("UPDATE folders SET parent_id=?1,position=?2 WHERE id=?3", params![parent, i as i64, it.id]).map_err(e)?;
            } else {
                t.execute("UPDATE hosts SET folder_id=?1,position=?2 WHERE id=?3", params![parent, i as i64, it.id]).map_err(e)?;
            }
        }
        t.commit().map_err(e)
    }
    pub fn shortcut(&self, folder: i64, host: i64, add: bool) -> Res<()> {
        self.run(if add { "INSERT OR IGNORE INTO shortcuts(folder_id,host_id) VALUES(?1,?2)" } else { "DELETE FROM shortcuts WHERE folder_id=?1 AND host_id=?2" }, [folder, host]).map(|_| ())
    }

    pub fn groups(&self) -> Res<Vec<Group>> {
        let c = self.c();
        let mut s = c.prepare("SELECT id,name FROM groups ORDER BY name COLLATE NOCASE").map_err(e)?;
        let v = s.query_map([], |r| Ok(Group { id: r.get(0)?, name: r.get(1)? })).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        Ok(v)
    }
    pub fn group_save(&self, id: Option<i64>, name: &str) -> Res<i64> {
        let name = clean_name(name)?;
        let c = self.c();
        let dup = |x| unique(x, "já existe um grupo com esse nome");
        match id {
            Some(id) => { c.execute("UPDATE groups SET name=?1 WHERE id=?2", params![name, id]).map_err(dup)?; Ok(id) }
            None => { c.execute("INSERT INTO groups(name) VALUES(?1)", [name]).map_err(dup)?; Ok(c.last_insert_rowid()) }
        }
    }
    pub fn group_delete(&self, id: i64) -> Res<()> { self.run("DELETE FROM groups WHERE id=?1", [id]).map(|_| ()) }

    pub fn credentials(&self) -> Res<Vec<Credential>> {
        let mut v: Vec<Credential> = {
            let c = self.c();
            let mut s = c.prepare(&format!("{CRED} ORDER BY name COLLATE NOCASE")).map_err(e)?;
            let v = s.query_map([], cred).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
            v
        };
        for x in &mut v {
            x.has_password = vault::get(&vault::key(&x.secret_ref, "password"))?.is_some();
            x.has_enable = vault::get(&vault::key(&x.secret_ref, "enable"))?.is_some();
        }
        Ok(v)
    }
    pub fn credential(&self, id: i64) -> Res<Credential> {
        self.c().query_row(&format!("{CRED} WHERE id=?1"), [id], cred).optional().map_err(e)?.ok_or("login salvo não encontrado".into())
    }
    pub fn credential_save(&self, id: Option<i64>, i: &CredentialInput) -> Res<i64> {
        let name = clean_name(&i.name)?;
        let user = i.username.trim();
        if user.is_empty() || user.chars().any(char::is_control) { return Err("informe o usuário".into()); }
        for s in [&i.password, &i.passphrase, &i.enable].into_iter().flatten() {
            if s.chars().any(char::is_control) || s.len() > 1000 { return Err("a senha tem caractere que não dá para digitar".into()); }
        }
        let after = check_after_login(i.after_login.as_deref().unwrap_or(""))?;
        let key = i.key_path.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let dup = |x| unique(x, "já existe um login salvo com esse nome");
        let (id, secret_ref) = match id {
            Some(id) => {
                let r = self.credential(id)?.secret_ref;
                self.c().execute("UPDATE credentials SET name=?1,username=?2,telnet=?3,after_login=?4,key_path=?5,group_id=?6 WHERE id=?7", params![name, user, i.telnet, after, key, i.group_id, id]).map_err(dup)?;
                (id, r)
            }
            None => {
                let r = random_hex(16);
                let c = self.c();
                c.execute("INSERT INTO credentials(name,username,secret_ref,telnet,after_login,key_path,group_id) VALUES(?1,?2,?3,?4,?5,?6,?7)", params![name, user, r, i.telnet, after, key, i.group_id]).map_err(dup)?;
                (c.last_insert_rowid(), r)
            }
        };
        for (kind, v) in [("password", &i.password), ("passphrase", &i.passphrase), ("enable", &i.enable)] {
            let k = vault::key(&secret_ref, kind);
            match v.as_deref() { None => {} Some("") => vault::delete(&k)?, Some(s) => vault::set(&k, s)? }
        }
        Ok(id)
    }
    pub fn credential_delete(&self, id: i64) -> Res<()> {
        let c = self.credential(id)?;
        for k in vault::KINDS { vault::delete(&vault::key(&c.secret_ref, k))?; }
        self.run("DELETE FROM credentials WHERE id=?1", [id]).map(|_| ())
    }
    pub fn secret(&self, c: &Credential, kind: &str) -> Res<Option<String>> { vault::get(&vault::key(&c.secret_ref, kind)) }
    /// Cópia com o mesmo usuário e as mesmas senhas.
    pub fn credential_input(&self, id: i64) -> Res<CredentialInput> {
        let c = self.credential(id)?;
        Ok(CredentialInput { password: self.secret(&c, "password")?, passphrase: self.secret(&c, "passphrase")?, enable: self.secret(&c, "enable")?,
            name: c.name, username: c.username, telnet: c.telnet, after_login: c.after_login, key_path: c.key_path, group_id: c.group_id })
    }

    pub fn known_host(&self, address: &str, port: u16) -> Res<Option<KnownHost>> {
        self.c().query_row("SELECT algorithm,fingerprint FROM known_hosts WHERE address=?1 AND port=?2", params![address, port], |r| Ok(KnownHost { algorithm: r.get(0)?, fingerprint: r.get(1)? })).optional().map_err(e)
    }
    pub fn known_host_set(&self, address: &str, port: u16, algorithm: &str, fingerprint: &str) -> Res<()> {
        self.run("INSERT OR REPLACE INTO known_hosts VALUES(?1,?2,?3,?4,?5)", params![address, port, algorithm, fingerprint, now()]).map(|_| ())
    }
    /// Outro equipamento no mesmo IP: esquece chave, login e nome do antigo. Devolve o histórico a apagar.
    pub fn forget_equipment(&self, address: &str, port: u16) -> Res<Vec<String>> {
        self.run("DELETE FROM known_hosts WHERE address=?1 AND port=?2", params![address, port])?;
        let Some(h) = self.find_host(address, port, "ssh")? else { return Ok(vec![]) };
        let files = self.history_files(h.id)?;
        self.run("DELETE FROM history WHERE host_id=?1", [h.id])?;
        self.run("UPDATE hosts SET credential_id=NULL,name=NULL,detected_name=NULL,legacy=0,history=0 WHERE id=?1", [h.id])?;
        Ok(files)
    }
    pub fn history_files(&self, host: i64) -> Res<Vec<String>> {
        let c = self.c();
        let mut s = c.prepare("SELECT file FROM history WHERE host_id=?1").map_err(e)?;
        let v = s.query_map([host], |r| r.get(0)).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credencial_guarda_senha_so_no_cofre() {
        let s = Store::memory();
        let id = s.credential_save(None, &CredentialInput { name: "a".into(), username: "u".into(), password: Some("p@ss".into()), enable: Some("en".into()), ..Default::default() }).unwrap();
        assert_eq!(s.credential_input(id).unwrap().password.as_deref(), Some("p@ss"));
        s.credential_save(Some(id), &CredentialInput { name: "b".into(), username: "u2".into(), enable: Some("".into()), ..Default::default() }).unwrap();
        let i = s.credential_input(id).unwrap();
        assert_eq!((i.name.as_str(), i.password.as_deref(), i.enable), ("b", Some("p@ss"), None));
        let r = s.credential(id).unwrap().secret_ref;
        s.credential_delete(id).unwrap();
        assert_eq!(vault::get(&vault::key(&r, "password")).unwrap(), None);
    }
    #[test]
    fn pastas_nao_entram_em_si_mesmas_nem_somem_cheias() {
        let s = Store::memory();
        let a = s.folder_save(None, "A", None).unwrap();
        let b = s.folder_save(None, "B", Some(a)).unwrap();
        assert!(s.folder_save(None, "a", None).is_err());
        assert!(s.reorder(Some(b), &[OrderItem { kind: "folder".into(), id: a }]).is_err());
        assert!(s.folder_delete(a).is_err());
        let h = s.host_save(None, "10.0.0.1", 22, "ssh", None, None, None).unwrap();
        s.reorder(Some(b), &[OrderItem { kind: "host".into(), id: h }]).unwrap();
        assert_eq!(s.host(h).unwrap().folder_id, Some(b));
        assert!(s.host_save(None, "10.0.0.1", 22, "ssh", None, None, None).is_err());
    }
    #[test]
    fn depois_de_entrar_so_leitura() {
        assert!(check_after_login("show run | include vlan").unwrap().is_some());
        assert!(check_after_login("terminal length 0").is_ok());
        for x in ["reload", "show run | redirect tftp://x", "export file=x", "show run\nreload", "show x; reload"] { assert!(check_after_login(x).is_err(), "{x}"); }
    }
}
