//! Atualização pelo repositório do programa no GitHub. Só roda quando a pessoa pede.
//! `downloads/versao.json` diz qual é a versão mais nova; o arquivo é conferido pelo SHA-256.
use crate::{random_hex, vault, Res};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::{Path, PathBuf}, sync::Arc, time::Duration};
use ureq::{tls::{RootCerts, TlsConfig}, Agent};

pub const SOURCE: &str = "https://api.github.com/repos/llk2420/tft-ssh-client/contents/downloads";
pub const TOKEN_PAGE: &str = "https://github.com/settings/personal-access-tokens/new?name=TFT%20SSH%20Client&description=Atualizacoes%20do%20programa&contents=read";
const KEY: &str = "github-update";
const MAX: u64 = 100 << 20;
const TEMP: &str = "tft-atualizacao-";

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Package { pub arquivo: String, pub sha256: String, pub bytes: u64 }
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Manifest { pub versao: String, #[serde(default)] pub data: String, #[serde(default)] pub novidades: Vec<String>, pub instalador: Package, pub portatil: Package }

/// "PRIVADO" e "TOKEN" são avisos para a tela pedir o código de acesso.
pub const NO_ACCESS: &str = "PRIVADO";
pub const BAD_TOKEN: &str = "TOKEN";

fn version(s: &str) -> Option<[u32; 3]> {
    let v: Vec<u32> = s.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}
pub fn newer(found: &str, mine: &str) -> bool { matches!((version(found), version(mine)), (Some(a), Some(b)) if a > b) }
fn check(m: &Manifest) -> Res<()> {
    let name = |n: &str, ext: &str| n.len() < 80 && n.ends_with(ext) && !n.starts_with('.') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    let sum = |p: &Package| p.sha256.len() == 64 && p.sha256.bytes().all(|b| b.is_ascii_hexdigit()) && p.bytes > 0 && p.bytes <= MAX;
    if version(&m.versao).is_some() && name(&m.instalador.arquivo, ".exe") && name(&m.portatil.arquivo, ".zip") && sum(&m.instalador) && sum(&m.portatil) { Ok(()) } else { Err("a informação da versão no GitHub está incompleta".into()) }
}

pub fn token() -> Res<Option<String>> { vault::get(KEY) }
pub fn set_token(t: Option<&str>) -> Res<()> { match t { Some(t) => vault::set(KEY, t), None => vault::delete(KEY) } }

pub struct Source { base: String, token: Option<String>, agent: Agent }
impl Source {
    #[allow(deprecated)] // o outro provedor precisa de ferramentas que não existem na compilação cruzada
    pub fn new(base: &str, token: Option<String>) -> Res<Self> {
        let token = token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        if token.as_ref().is_some_and(|t| t.len() > 300 || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) { return Err(BAD_TOKEN.into()); }
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider())).build();
        let agent = Agent::config_builder().tls_config(tls).https_only(base.starts_with("https://")).http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(20))).timeout_global(Some(Duration::from_secs(900))).build().into();
        Ok(Source { base: base.into(), token, agent })
    }
    fn get(&self, file: &str) -> Res<ureq::http::Response<ureq::Body>> {
        let mut r = self.agent.get(format!("{}/{file}", self.base)).header("User-Agent", "TFT-SSH-Client").header("Accept", "application/vnd.github.raw+json");
        if let Some(t) = &self.token { r = r.header("Authorization", format!("Bearer {t}")); }
        let r = r.call().map_err(|_| "não consegui falar com o GitHub. Confira a internet e tente de novo".to_string())?;
        match r.status().as_u16() {
            200 => Ok(r),
            401 => Err(BAD_TOKEN.into()),
            404 => Err(NO_ACCESS.into()),
            403 | 429 => Err("o GitHub recusou o pedido, talvez por excesso de consultas. Tente de novo mais tarde".into()),
            c => Err(format!("o GitHub respondeu com o erro {c}. Tente de novo mais tarde")),
        }
    }
    pub fn manifest(&self) -> Res<Manifest> {
        let b = self.get("versao.json")?.body_mut().with_config().limit(256 << 10).read_to_vec().map_err(|_| "a resposta do GitHub veio cortada".to_string())?;
        let m: Manifest = serde_json::from_slice(&b).map_err(|_| "a informação da versão no GitHub está incompleta".to_string())?;
        check(&m)?;
        Ok(m)
    }
    /// Baixa e confere. Nada é gravado em disco antes da conferência.
    pub fn download(&self, p: &Package, step: impl Fn(u64, u64)) -> Res<Vec<u8>> {
        let mut r = self.get(&p.arquivo)?;
        let mut body = r.body_mut().with_config().limit(p.bytes + 1).reader();
        let (mut out, mut buf) = (Vec::with_capacity(p.bytes as usize), vec![0u8; 64 << 10]);
        loop {
            let n = body.read(&mut buf).map_err(|_| "o download foi interrompido. Tente de novo".to_string())?;
            if n == 0 { break; }
            out.extend_from_slice(&buf[..n]);
            step(out.len() as u64, p.bytes);
        }
        let sum: String = Sha256::digest(&out).iter().map(|b| format!("{b:02x}")).collect();
        if out.len() as u64 != p.bytes || !sum.eq_ignore_ascii_case(&p.sha256) { return Err("o arquivo baixado não confere com o publicado, então não foi instalado. Tente de novo".into()); }
        Ok(out)
    }
}
/// Pasta temporária nova a cada vez, para ninguém deixar outro arquivo no lugar.
pub fn save_installer(name: &str, data: &[u8]) -> Res<PathBuf> {
    let d = std::env::temp_dir().join(format!("{TEMP}{}", random_hex(12)));
    fs::create_dir(&d).and_then(|_| { let p = d.join(name); fs::write(&p, data).map(|_| p) }).map_err(|_| "não foi possível gravar o instalador".into())
}
/// Apaga instaladores de atualizações anteriores.
pub fn clean(temp: &Path) {
    for f in fs::read_dir(temp).into_iter().flatten().flatten() {
        if f.file_name().to_string_lossy().strip_prefix(TEMP).is_some_and(|r| r.len() == 24 && r.bytes().all(|b| b.is_ascii_hexdigit())) && f.file_type().is_ok_and(|t| t.is_dir()) { let _ = fs::remove_dir_all(f.path()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{BufRead, BufReader, Write}, net::TcpListener};
    /// Servidor que exige o token, como o GitHub faz em repositório privado.
    fn server(manifest: String, file: Vec<u8>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/d", l.local_addr().unwrap());
        std::thread::spawn(move || for c in l.incoming() {
            let mut c = c.unwrap();
            let h: Vec<String> = BufReader::new(c.try_clone().unwrap()).lines().map_while(|l| l.ok()).take_while(|l| !l.is_empty()).collect();
            let auth = h.iter().find_map(|l| l.to_lowercase().starts_with("authorization:").then(|| l[14..].trim().to_string()));
            let (code, body) = match auth.as_deref() {
                None => (404, vec![]), Some("Bearer bom") if h[0].contains("/versao.json ") => (200, manifest.clone().into_bytes()),
                Some("Bearer bom") if h[0].contains("/app.exe ") => (200, file.clone()), Some("Bearer bom") => (404, vec![]), _ => (401, vec![]),
            };
            let _ = c.write_all(format!("HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).and_then(|_| c.write_all(&body));
        });
        base
    }
    fn json(sum: &str, n: usize, exe: &str) -> String { format!(r#"{{"versao":"0.5.0","novidades":["a"],"instalador":{{"arquivo":"{exe}","sha256":"{sum}","bytes":{n}}},"portatil":{{"arquivo":"app.zip","sha256":"{sum}","bytes":{n}}}}}"#) }
    #[test]
    fn compara_versoes() {
        assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.4.0"));
        for (a, b) in [("0.4.0", "0.4.0"), ("0.3.9", "0.4.0"), ("x", "0.4.0"), ("0.5", "0.4.0"), ("0.5.0-beta", "0.4.0")] { assert!(!newer(a, b), "{a}"); }
    }
    #[test]
    fn baixa_confere_e_pede_acesso() {
        let data = vec![7u8; 200_000];
        let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        let base = server(json(&sum, data.len(), "app.exe"), data.clone());
        let src = |t: Option<&str>| Source::new(&base, t.map(Into::into)).unwrap();
        assert_eq!(src(None).manifest().unwrap_err(), NO_ACCESS);
        assert_eq!(src(Some("ruim")).manifest().unwrap_err(), BAD_TOKEN);
        assert_eq!(Source::new(&base, Some("a b\r\n".into())).err().unwrap(), BAD_TOKEN);
        let m = src(Some(" bom ")).manifest().unwrap();
        let last = std::cell::Cell::new((0, 0));
        assert_eq!(src(Some("bom")).download(&m.instalador, |a, b| last.set((a, b))).unwrap(), data);
        assert_eq!(last.get(), (200_000, 200_000));
        // conteúdo trocado, menor ou maior que o anunciado
        for bad in [Package { sha256: "0".repeat(64), ..m.instalador.clone() }, Package { bytes: 1000, ..m.instalador.clone() }, Package { bytes: 300_000, ..m.instalador.clone() }] { assert!(src(Some("bom")).download(&bad, |_, _| {}).is_err()); }
    }
    #[test]
    fn recusa_nome_perigoso() {
        for n in ["../app.exe", "a/b.exe", "a\\\\b.exe", ".exe", "app.bat", "a b.exe"] { let m: Manifest = serde_json::from_str(&json(&"0".repeat(64), 5, n)).unwrap(); assert!(check(&m).is_err(), "{n}"); }
    }
    #[test]
    fn limpa_so_o_que_e_dele() {
        let t = std::env::temp_dir().join(format!("teste-{}", random_hex(6)));
        for d in ["tft-atualizacao-aaaaaaaaaaaaaaaaaaaaaaaa", "tft-atualizacao-fotos", "outra"] { fs::create_dir_all(t.join(d)).unwrap(); }
        clean(&t);
        let mut v: Vec<_> = fs::read_dir(&t).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        assert_eq!(v, ["outra", "tft-atualizacao-fotos"]);
        let _ = fs::remove_dir_all(&t);
    }
}
