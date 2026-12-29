//! Importa CSV e MobaXterm; exporta sessões e credenciais em arquivo criptografado.
use crate::{crypt, db::{clean_address, CredentialInput, Store}, e, Res};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item { pub address: String, pub port: u16, pub protocol: String, pub name: Option<String>, pub folder: Vec<String> }
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Parsed { pub items: Vec<Item>, pub errors: Vec<String> }

fn text(data: &[u8]) -> String {
    match std::str::from_utf8(data) {
        Ok(s) => s.trim_start_matches('\u{feff}').into(),
        Err(_) => data.iter().map(|b| *b as char).collect(), // Latin-1, como o Excel e o MobaXterm gravam
    }
}
fn split_csv(line: &str, d: char) -> Vec<String> {
    let (mut out, mut cur, mut q) = (vec![], String::new(), false);
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => { cur.push('"'); it.next(); }
            '"' => q = !q,
            c if c == d && !q => out.push(std::mem::take(&mut cur).trim().into()),
            c => cur.push(c),
        }
    }
    out.push(cur.trim().into());
    out
}
fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'á' | 'ã' | 'â' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' => 'u', 'ç' => 'c', c => c }).collect()
}
fn folders(s: &str, seps: &[char]) -> Vec<String> { s.split(seps).map(str::trim).filter(|x| !x.is_empty()).map(Into::into).collect() }

pub fn parse(data: &[u8], file_password: Option<&str>) -> Res<Parsed> {
    if data.len() > 5 << 20 { return Err("arquivo grande demais (máximo 5 MB)".into()); }
    if crypt::is_file(data) {
        let p = file_password.filter(|p| !p.is_empty()).ok_or("SENHA")?;
        let items = serde_json::from_slice(&crypt::open_file(b'S', p, data)?).map_err(|_| "conteúdo inválido no arquivo".to_string())?;
        return Ok(Parsed { items, errors: vec![] });
    }
    let t = text(data);
    if t.contains("[Bookmarks") { Ok(parse_moba(&t)) } else { parse_csv(&t) }
}
fn parse_csv(t: &str) -> Res<Parsed> {
    let mut lines = t.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
    let (_, head) = lines.next().ok_or("arquivo vazio")?;
    let d = if head.contains(';') { ';' } else if head.contains('\t') { '\t' } else { ',' };
    let cols: Vec<String> = split_csv(head, d).iter().map(|c| plain(c)).collect();
    if cols.iter().any(|c| ["senha", "password", "passwd", "pwd", "pass"].contains(&c.as_str())) {
        return Err("o arquivo tem coluna de senha; apague a coluna e tente de novo".into());
    }
    let find = |n: &[&str]| cols.iter().position(|c| n.contains(&c.as_str()));
    let addr = find(&["endereco", "address", "ip", "host", "hostname"]).ok_or("o CSV precisa de uma coluna “endereco” (ou “ip”) no cabeçalho")?;
    let (port, proto, name, folder) = (find(&["porta", "port"]), find(&["protocolo", "protocol"]), find(&["nome", "name", "descricao", "description"]), find(&["pasta", "folder", "grupo", "group"]));
    let mut out = Parsed::default();
    for (n, l) in lines {
        let f = split_csv(l, d);
        let get = |i: Option<usize>| i.and_then(|i| f.get(i)).filter(|s| !s.is_empty());
        let r = (|| -> Res<Item> {
            let protocol = get(proto).map(|s| s.to_lowercase()).unwrap_or("ssh".into());
            if protocol != "ssh" && protocol != "telnet" { return Err(format!("protocolo “{protocol}” não aceito")); }
            let p = match get(port) { Some(p) => p.parse().ok().filter(|p| *p > 0).ok_or(format!("porta “{p}” inválida"))?, None => if protocol == "ssh" { 22 } else { 23 } };
            Ok(Item { address: clean_address(get(Some(addr)).ok_or("sem endereço")?)?, port: p, protocol, name: get(name).cloned(), folder: get(folder).map(|s| folders(s, &['/', '\\'])).unwrap_or_default() })
        })();
        match r { Ok(i) => out.items.push(i), Err(x) => out.errors.push(format!("linha {}: {x}", n + 1)) }
    }
    Ok(out)
}
fn parse_moba(t: &str) -> Parsed {
    let (mut out, mut folder) = (Parsed::default(), vec![]);
    for l in t.lines() {
        let l = l.trim();
        if l.starts_with('[') { folder = vec![]; continue; }
        let Some((k, v)) = l.split_once('=') else { continue };
        if k == "SubRep" { folder = folders(v, &['\\']); continue; }
        if k == "ImgNum" { continue; }
        // nome=#109#0%endereço%porta%usuário%...  (0 = SSH, 1 = Telnet)
        let Some(rest) = v.trim_start().strip_prefix('#').and_then(|v| v.split_once('#')).map(|x| x.1) else { continue };
        let f: Vec<&str> = rest.split('%').collect();
        let protocol = match f[0] { "0" => "ssh", "1" => "telnet", _ => { out.errors.push(format!("“{k}”: não é SSH nem Telnet")); continue } };
        match (f.get(1).ok_or("sem endereço".to_string()).and_then(|a| clean_address(a)), f.get(2).and_then(|p| p.parse::<u16>().ok()).filter(|p| *p > 0)) {
            (Ok(address), Some(port)) => out.items.push(Item { address, port, protocol: protocol.into(), name: Some(k.trim().into()), folder: folder.clone() }),
            _ => out.errors.push(format!("“{k}”: endereço ou porta inválidos")),
        }
    }
    out
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Applied { pub created: usize, pub existing: usize }
pub fn apply(s: &Store, items: &[Item]) -> Res<Applied> {
    if items.len() > 10000 { return Err("sessões demais no arquivo (máximo 10000)".into()); }
    let mut a = Applied { created: 0, existing: 0 };
    let mut known = s.tree()?.folders;
    for i in items {
        let address = clean_address(&i.address)?;
        if s.find_host(&address, i.port, &i.protocol)?.is_some() { a.existing += 1; continue; }
        let mut parent = None;
        for f in i.folder.iter().take(10) {
            let f = f.replace('/', "-");
            parent = Some(match known.iter().find(|k| k.parent_id == parent && k.name.to_lowercase() == f.to_lowercase()) {
                Some(k) => k.id,
                None => { let id = s.folder_save(None, &f, parent)?; known.push(crate::db::Folder { id, name: f, parent_id: parent, position: None }); id }
            });
        }
        s.host_save(None, &address, i.port, &i.protocol, i.name.as_deref(), parent, None)?;
        a.created += 1;
    }
    Ok(a)
}
pub fn export(s: &Store, password: &str) -> Res<Vec<u8>> {
    let t = s.tree()?;
    let path = |mut f: Option<i64>| { let mut v = vec![]; while let Some(x) = f.and_then(|f| t.folders.iter().find(|y| y.id == f)) { v.insert(0, x.name.clone()); f = x.parent_id; } v };
    let items: Vec<Item> = t.hosts.iter().map(|h| Item { address: h.address.clone(), port: h.port, protocol: h.protocol.clone(), name: h.name.clone().or(h.detected_name.clone()), folder: path(h.folder_id) }).collect();
    crypt::seal_file(b'S', password, &serde_json::to_vec(&items).map_err(e)?)
}

#[derive(Serialize, Deserialize)]
struct Cred { name: String, username: String, telnet: bool, after_login: Option<String>, group: Option<String>, password: Option<String>, enable: Option<String> }
/// Login por chave não vai: o arquivo guarda só o caminho, que não existe no outro PC.
pub fn export_credentials(s: &Store, ids: &[i64], password: &str) -> Res<Vec<u8>> {
    let groups = s.groups()?;
    let mut v = vec![];
    for id in ids {
        let i = s.credential_input(*id)?;
        if i.key_path.is_some() { return Err(format!("“{}” entra com chave SSH e não pode ser exportado", i.name)); }
        v.push(Cred { group: groups.iter().find(|g| Some(g.id) == i.group_id).map(|g| g.name.clone()), name: i.name, username: i.username, telnet: i.telnet, after_login: i.after_login, password: i.password, enable: i.enable });
    }
    if v.is_empty() { return Err("escolha pelo menos um login".into()); }
    crypt::seal_file(b'C', password, &serde_json::to_vec(&v).map_err(e)?)
}
pub fn import_credentials(s: &Store, data: &[u8], password: &str) -> Res<usize> {
    let v: Vec<Cred> = serde_json::from_slice(&crypt::open_file(b'C', password, data)?).map_err(|_| "conteúdo inválido no arquivo".to_string())?;
    let mut names: Vec<String> = s.credentials()?.iter().map(|c| c.name.to_lowercase()).collect();
    let n = v.len();
    for c in v {
        let group_id = match &c.group { Some(g) => Some(match s.groups()?.iter().find(|x| x.name.to_lowercase() == g.to_lowercase()) { Some(x) => x.id, None => s.group_save(None, g)? }), None => None };
        let mut name = c.name.clone();
        let mut k = 2;
        while names.contains(&name.to_lowercase()) { name = format!("{} {k}", c.name); k += 1; }
        names.push(name.to_lowercase());
        s.credential_save(None, &CredentialInput { name, username: c.username, telnet: c.telnet, after_login: c.after_login, group_id, password: c.password, enable: c.enable, ..Default::default() })?;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_moba_e_arquivo_proprio() {
        let p = parse("Endereço;Porta;Protocolo;Nome;Pasta\n10.0.0.1;;;\"Core; SP\";POP/SP\n10.0.0.2;23;telnet;;\n10.0.0.3;99999;;;\n".as_bytes(), None).unwrap();
        assert_eq!((p.items.len(), p.errors.len()), (2, 1));
        assert_eq!((p.items[0].port, p.items[0].name.as_deref(), p.items[0].folder.len()), (22, Some("Core; SP"), 2));
        assert!(parse(b"ip,senha\n1.1.1.1,x", None).is_err());
        let m = parse(b"[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\n[Bookmarks_1]\r\nSubRep=Clientes\\SP\r\nImgNum=41\r\nR1=#109#0%10.1.1.1%2222%admin%%-1%-1\r\nOLT=#98#1%10.1.1.2%23%%%2\r\nPC=#91#4%10.1.1.3%3389%\r\n", None).unwrap();
        assert_eq!((m.items.len(), m.errors.len(), m.items[1].protocol.as_str(), m.items[0].folder.join("/").as_str()), (2, 1, "telnet", "Clientes/SP"));
        let s = Store::memory();
        assert_eq!(apply(&s, &m.items).unwrap(), Applied { created: 2, existing: 0 });
        assert_eq!(apply(&s, &m.items).unwrap(), Applied { created: 0, existing: 2 });
        let f = export(&s, "doze caracteres").unwrap();
        assert_eq!(parse(&f, None).unwrap_err(), "SENHA");
        let mut back = parse(&f, Some("doze caracteres")).unwrap().items;
        back.sort_by(|a, b| a.address.cmp(&b.address));
        assert_eq!(back, m.items);
    }
    #[test]
    fn credenciais_entre_computadores() {
        let s = Store::memory();
        let g = s.group_save(None, "OLT").unwrap();
        let id = s.credential_save(None, &CredentialInput { name: "noc".into(), username: "noc".into(), password: Some("pw".into()), group_id: Some(g), ..Default::default() }).unwrap();
        let f = export_credentials(&s, &[id], "doze caracteres").unwrap();
        let d = Store::memory();
        import_credentials(&d, &f, "doze caracteres").unwrap();
        import_credentials(&d, &f, "doze caracteres").unwrap();
        let c = d.credentials().unwrap();
        assert_eq!((c.len(), c[1].name.as_str(), c[0].has_password), (2, "noc 2", true));
    }
}
