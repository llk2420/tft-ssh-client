//! Terminal de rede: ping, tracert, mtr, porta e dns saindo deste computador.
pub mod icmp;
mod tools;
use crate::{session::*, Res};
use std::sync::{atomic::{AtomicBool, AtomicU16, Ordering::SeqCst}, Arc, Mutex};
use tokio::sync::mpsc::UnboundedReceiver;

pub const PROMPT: &str = "\x1b[1;38;2;196;92;96mtft\x1b[0m> ";
const NAMES: [&str; 10] = ["ajuda", "dns", "ip", "limpar", "mtr", "ping", "porta", "sair", "tcp", "tracert"];

/// Saída e cancelamento de um comando em execução.
#[derive(Clone)]
pub struct Term { sink: Sink, stop: Arc<AtomicBool>, pub cols: Arc<AtomicU16>, pub rows: Arc<AtomicU16> }
impl Term {
    pub fn new(sink: Sink, cols: u16, rows: u16) -> Self { Term { sink, stop: Default::default(), cols: Arc::new(cols.into()), rows: Arc::new(rows.into()) } }
    pub fn put(&self, s: &str) { (self.sink)(Event::Output(s.replace('\n', "\r\n").into_bytes())); }
    pub fn line(&self, s: impl AsRef<str>) { self.put(&format!("{}\n", s.as_ref())); }
    pub fn stopped(&self) -> bool { self.stop.load(SeqCst) }
    pub fn cancel(&self) { self.stop.store(true, SeqCst); }
    /// Espera sem atrasar o Ctrl+C.
    pub fn sleep(&self, d: std::time::Duration) {
        let end = std::time::Instant::now() + d;
        while !self.stopped() { let left = end.saturating_duration_since(std::time::Instant::now()); if left.is_zero() { break; } std::thread::sleep(left.min(std::time::Duration::from_millis(50))); }
    }
}
/// Executa uma linha. `Err` é mensagem para a pessoa.
pub fn exec(line: &str, t: &Term) -> Res<()> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let Some(cmd) = w.first() else { return Ok(()) };
    match cmd.to_lowercase().trim_end_matches(".exe") {
        "ping" => tools::ping(&w[1..], t),
        "tracert" | "traceroute" | "trace" => tools::tracert(&w[1..], t),
        "mtr" | "winmtr" | "pathping" => tools::mtr(&w[1..], t),
        "porta" | "port" | "tcp" | "tcping" | "telnet" | "nc" => tools::port(&w[1..], t),
        "dns" | "nslookup" => tools::dns(&w[1..], t),
        "ip" | "ipconfig" => tools::ip(t),
        "ajuda" | "help" | "?" => { t.put(tools::HELP); Ok(()) }
        "limpar" | "cls" | "clear" => { t.put("\x1b[2J\x1b[3J\x1b[H"); Ok(()) }
        c => Err(format!("não conheço “{c}”. Digite ajuda para ver os comandos.")),
    }
}

#[derive(Default)]
struct Editor { line: Vec<char>, pos: usize, hist: Vec<String>, at: usize, esc: String }
enum Key { Draw, Run(String), Quit, None }
impl Editor {
    fn draw(&self) -> String {
        let back = self.line.len() - self.pos;
        format!("\r{PROMPT}{}\x1b[K{}", self.line.iter().collect::<String>(), if back > 0 { format!("\x1b[{back}D") } else { String::new() })
    }
    fn set(&mut self, s: &str) { self.line = s.chars().collect(); self.pos = self.line.len(); }
    fn key(&mut self, c: char) -> Key {
        if !self.esc.is_empty() {
            self.esc.push(c);
            if self.esc.len() == 2 && (c == '[' || c == 'O') { return Key::None; }
            if !(c.is_ascii_alphabetic() || c == '~') && self.esc.len() < 8 { return Key::None; }
            match std::mem::take(&mut self.esc).trim_start_matches(['\x1b', '[', 'O']) {
                "A" => if self.at > 0 { self.at -= 1; let s = self.hist[self.at].clone(); self.set(&s); },
                "B" => if self.at < self.hist.len() { self.at += 1; let s = self.hist.get(self.at).cloned().unwrap_or_default(); self.set(&s); },
                "C" => self.pos = (self.pos + 1).min(self.line.len()),
                "D" => self.pos = self.pos.saturating_sub(1),
                "H" | "1~" => self.pos = 0,
                "F" | "4~" => self.pos = self.line.len(),
                "3~" => if self.pos < self.line.len() { self.line.remove(self.pos); },
                _ => {}
            }
            return Key::Draw;
        }
        match c {
            '\x1b' => { self.esc.push(c); return Key::None; }
            '\r' | '\n' => {
                let s: String = self.line.drain(..).collect::<String>().trim().into();
                self.pos = 0;
                if !s.is_empty() && self.hist.last() != Some(&s) { self.hist.push(s.clone()); }
                self.at = self.hist.len();
                return Key::Run(s);
            }
            '\x7f' | '\x08' => if self.pos > 0 { self.pos -= 1; self.line.remove(self.pos); },
            '\x01' => self.pos = 0,
            '\x05' => self.pos = self.line.len(),
            '\x15' => { self.line.drain(..self.pos); self.pos = 0; }
            '\x04' if self.line.is_empty() => return Key::Quit,
            '\t' => {
                let s: String = self.line.iter().collect();
                let m: Vec<_> = NAMES.iter().filter(|n| n.starts_with(&s.to_lowercase())).collect();
                if !s.is_empty() && m.len() == 1 { self.set(&format!("{} ", m[0])); }
            }
            c if !c.is_control() => { self.line.insert(self.pos, c); self.pos += 1; }
            _ => return Key::None,
        }
        Key::Draw
    }
}

pub fn start(first: Option<String>, cols: u16, rows: u16, mut rx: UnboundedReceiver<Input>, sink: Sink, done: Done) {
    std::thread::spawn(move || {
        let _done = done;
        let t = Term::new(sink.clone(), cols, rows);
        let busy = Arc::new(AtomicBool::new(false));
        let ed = Arc::new(Mutex::new(Editor::default()));
        t.put("\x1b[1mFerramentas de rede\x1b[0m, direto deste computador. Ex.: ping 8.8.8.8 -t, tracert, mtr, porta 10.0.0.1 22,443\n\x1b[90mDigite ajuda para ver tudo. Ctrl+C para o que estiver rodando.\x1b[0m\n\n");
        let run = |line: String| {
            t.stop.store(false, SeqCst);
            busy.store(true, SeqCst);
            let (t, busy, ed) = (t.clone(), busy.clone(), ed.clone());
            std::thread::spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exec(&line, &t))).unwrap_or(Err("o comando falhou".into()));
                if let Err(m) = r { t.line(format!("\x1b[31m{m}\x1b[0m")); }
                let e = ed.lock().unwrap();
                busy.store(false, SeqCst);
                t.put(&e.draw());
            });
        };
        match first.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            Some(s) => { { let mut e = ed.lock().unwrap(); e.hist.push(s.clone()); e.at = 1; } t.put(&format!("{PROMPT}{s}\n")); run(s); }
            None => t.put(PROMPT),
        }
        let mut part = vec![];
        'all: while let Some(i) = rx.blocking_recv() {
            let data = match i { Input::Data(d) => d, Input::Text(s) => s.into_bytes(), Input::Resize(c, r) => { t.cols.store(c, SeqCst); t.rows.store(r, SeqCst); continue } Input::Close => break, _ => continue };
            part.extend(data);
            let n = match std::str::from_utf8(&part) { Ok(s) => s.len(), Err(x) if x.error_len().is_none() => x.valid_up_to(), Err(_) => { part.clear(); continue } };
            let text = String::from_utf8(part.drain(..n).collect()).unwrap_or_default();
            for c in text.chars() {
                if busy.load(SeqCst) { if c == '\x03' || c == 'q' { t.cancel(); } continue; }
                if c == '\x03' { let mut e = ed.lock().unwrap(); e.set(""); t.put(&format!("^C\n{PROMPT}")); continue; }
                if c == '\x0c' { t.put("\x1b[2J\x1b[H"); t.put(&ed.lock().unwrap().draw()); continue; }
                let k = ed.lock().unwrap().key(c);
                match k {
                    Key::Draw => t.put(&ed.lock().unwrap().draw()),
                    Key::Run(s) => { t.put("\n"); match s.to_lowercase().as_str() { "" => t.put(PROMPT), "sair" | "exit" | "quit" => break 'all, _ => run(s) } }
                    Key::Quit => break 'all,
                    Key::None => {}
                }
            }
        }
        t.cancel();
        sink(Event::State(State::Exit { message: "terminal de rede encerrado".into(), lost: false }));
    });
}
