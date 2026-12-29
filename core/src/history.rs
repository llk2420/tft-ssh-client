//! Histórico de sessão: texto com horário, em blocos criptografados. A chave fica no cofre.
use crate::{crypt, db::Store, e, now, random_hex, vault, watch::strip_ansi, Res};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::params;
use serde::Serialize;
use std::{fs, io::Write, path::{Path, PathBuf}, sync::Arc, time::Instant};

const KEEP_DAYS: i64 = 30;
const MAX: usize = 20 << 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry { pub id: i64, pub started_at: i64, pub ended_at: i64, pub bytes: i64 }

fn master() -> Res<[u8; 32]> {
    if let Some(k) = vault::get("history-master")? {
        return STANDARD.decode(k).ok().and_then(|v| v.try_into().ok()).ok_or("chave do histórico inválida".into());
    }
    let k = crypt::new_key()?;
    vault::set("history-master", &STANDARD.encode(k))?;
    Ok(k)
}
pub fn remove(dir: &Path, files: &[String]) {
    for f in files { let _ = fs::remove_file(dir.join(f)); }
}
pub fn prune(s: &Store, dir: &Path) -> Res<()> {
    let old: Vec<String> = {
        let c = s.0.lock().unwrap();
        let limit = now() - KEEP_DAYS * 86400;
        let v = c.prepare("SELECT file FROM history WHERE ended_at<?1").map_err(e)?.query_map([limit], |r| r.get(0)).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        c.execute("DELETE FROM history WHERE ended_at<?1", [limit]).map_err(e)?;
        v
    };
    remove(dir, &old);
    Ok(())
}
pub fn list(s: &Store, host: i64) -> Res<Vec<Entry>> {
    let c = s.0.lock().unwrap();
    let v = c.prepare("SELECT id,started_at,ended_at,bytes FROM history WHERE host_id=?1 ORDER BY id DESC").map_err(e)?
        .query_map([host], |r| Ok(Entry { id: r.get(0)?, started_at: r.get(1)?, ended_at: r.get(2)?, bytes: r.get(3)? })).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
    Ok(v)
}
fn file_of(s: &Store, id: i64) -> Res<String> {
    s.0.lock().unwrap().query_row("SELECT file FROM history WHERE id=?1", [id], |r| r.get(0)).map_err(|_| "sessão não encontrada".into())
}
pub fn read(s: &Store, dir: &Path, id: i64) -> Res<String> {
    let name = file_of(s, id)?;
    let data = fs::read(dir.join(&name)).map_err(|_| "o arquivo do histórico não existe mais".to_string())?;
    let key = master()?;
    let (mut out, mut p, mut n) = (Vec::new(), 0usize, 0u64);
    while p + 4 <= data.len() {
        let len = u32::from_le_bytes(data[p..p + 4].try_into().unwrap()) as usize;
        p += 4;
        match data.get(p..p + len).and_then(|b| crypt::open(&key, format!("{name}:{n}").as_bytes(), b).ok()) {
            Some(b) => out.extend(b),
            None => { out.extend("0\t[arquivo cortado ou alterado: o resto não pôde ser lido]\n".as_bytes()); break; }
        }
        p += len;
        n += 1;
    }
    Ok(String::from_utf8_lossy(&out).into())
}
pub fn delete(s: &Store, dir: &Path, id: i64) -> Res<()> {
    let f = file_of(s, id)?;
    s.0.lock().unwrap().execute("DELETE FROM history WHERE id=?1", [id]).map_err(e)?;
    remove(dir, &[f]);
    Ok(())
}

pub struct Recorder { store: Arc<Store>, path: PathBuf, name: String, id: i64, key: [u8; 32], raw: Vec<u8>, buf: String, blocks: u64, total: usize, last: Instant, full_screen: bool }
impl Recorder {
    pub fn start(store: Arc<Store>, dir: &Path, host: i64) -> Res<Self> {
        fs::create_dir_all(dir).map_err(e)?;
        let name = format!("{}.hist", random_hex(12));
        let key = master()?;
        let id = {
            let c = store.0.lock().unwrap();
            c.execute("INSERT INTO history(host_id,file,started_at,ended_at) VALUES(?1,?2,?3,?3)", params![host, name, now()]).map_err(e)?;
            c.last_insert_rowid()
        };
        Ok(Recorder { store, path: dir.join(&name), name, id, key, raw: vec![], buf: String::new(), blocks: 0, total: 0, last: Instant::now(), full_screen: false })
    }
    pub fn write(&mut self, data: &[u8]) {
        if self.total > MAX { return; }
        self.raw.extend_from_slice(data);
        while let Some(i) = self.raw.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.raw.drain(..=i).collect();
            self.line(&line);
        }
        if self.raw.len() > 64 * 1024 { let l = std::mem::take(&mut self.raw); self.line(&l); }
        if self.buf.len() > 16 * 1024 || self.last.elapsed().as_secs() >= 2 { self.flush(); }
    }
    fn line(&mut self, l: &[u8]) {
        let s = String::from_utf8_lossy(l);
        // programa de tela cheia (vim, top): não vira texto útil
        let on = s.rfind("\x1b[?1049h"); let off = s.rfind("\x1b[?1049l");
        if on > off { self.buf += &format!("{}\t[programa de tela cheia: não guardado]\n", now()); self.full_screen = true; return; }
        if off.is_some() { self.full_screen = false; return; }
        if self.full_screen { return; }
        let t = strip_ansi(&s);
        self.buf += &format!("{}\t{}\n", now(), t.trim_end_matches(['\r', '\n']));
    }
    pub fn flush(&mut self) {
        self.last = Instant::now();
        if self.buf.is_empty() { return; }
        let plain = std::mem::take(&mut self.buf);
        self.total += plain.len();
        let ok = crypt::seal(&self.key, format!("{}:{}", self.name, self.blocks).as_bytes(), plain.as_bytes()).and_then(|b| {
            let mut f = fs::OpenOptions::new().create(true).append(true).open(&self.path).map_err(e)?;
            let mut chunk = (b.len() as u32).to_le_bytes().to_vec();
            chunk.extend(b);
            f.write_all(&chunk).map_err(e)
        });
        if ok.is_ok() { self.blocks += 1; }
        let _ = self.store.0.lock().unwrap().execute("UPDATE history SET ended_at=?1,bytes=?2 WHERE id=?3", params![now(), self.total as i64, self.id]);
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        if !self.raw.is_empty() { let l = std::mem::take(&mut self.raw); self.line(&l); }
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grava_criptografado_e_le() {
        let dir = std::env::temp_dir().join(format!("sonda-{}", random_hex(4)));
        let s = Arc::new(Store::memory());
        let h = s.host_save(None, "10.0.0.1", 22, "ssh", None, None, None).unwrap();
        let mut r = Recorder::start(s.clone(), &dir, h).unwrap();
        r.write(b"\x1b[31mshow ver\x1b[0m\r\nVers"); r.flush(); r.write(b"ao 1\r\nR1#"); drop(r);
        let l = list(&s, h).unwrap();
        let t = read(&s, &dir, l[0].id).unwrap();
        assert!(t.contains("\tshow ver\n") && t.contains("\tVersao 1\n") && t.contains("\tR1#\n"), "{t}");
        let f = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        assert!(!String::from_utf8_lossy(&fs::read(f).unwrap()).contains("Versao"));
        delete(&s, &dir, l[0].id).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        let _ = fs::remove_dir(&dir);
    }
}
