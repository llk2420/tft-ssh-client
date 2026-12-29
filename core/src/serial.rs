//! Console por porta serial (COM). Uma só thread lê e escreve: no Windows, leitura e escrita
//! na mesma porta esperam uma pela outra.
use crate::{session::*, Res};
use serde::{Deserialize, Serialize};
use serialport::{DataBits, FlowControl, Parity, SerialPort, SerialPortType, StopBits};
use std::{collections::VecDeque, io::{ErrorKind, Read, Write}, time::{Duration, Instant}};
use tokio::sync::mpsc::{error::TryRecvError, UnboundedReceiver};

#[derive(Serialize, Clone, Debug)]
pub struct Port { pub path: String, pub label: String }
/// Portas que existem agora, em ordem: COM3 antes de COM10.
pub fn ports() -> Vec<Port> {
    let mut v: Vec<Port> = serialport::available_ports().unwrap_or_default().into_iter().map(|p| {
        let about = match p.port_type {
            // no Windows o nome do produto já costuma terminar com "(COM3)"
            SerialPortType::UsbPort(u) => u.product.map(|n| n.replace(&format!("({})", p.port_name), "").trim().to_string()).filter(|n| !n.is_empty()).unwrap_or("USB".into()),
            SerialPortType::BluetoothPort => "Bluetooth".into(),
            _ => String::new(),
        };
        Port { label: if about.is_empty() { p.port_name.clone() } else { format!("{} – {about}", p.port_name) }, path: p.port_name }
    }).collect();
    v.sort_by_key(|p| (p.path.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<u32>().unwrap_or(u32::MAX), p.path.clone()));
    v
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Config { pub path: String, pub baud: u32, pub data: u8, pub parity: String, pub stop: u8, pub flow: String, /** ms de espera depois de cada Enter, ao colar */ pub pause: u64 }

/// Só nome de porta: nunca um arquivo qualquer do computador.
fn clean_path(p: &str) -> Res<String> {
    let p = p.trim();
    #[cfg(windows)]
    { let u = p.to_ascii_uppercase(); if u.strip_prefix("COM").is_some_and(|n| (1..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())) { return Ok(u); } }
    #[cfg(not(windows))]
    if p.starts_with("/dev/") && !p.contains("..") { return Ok(p.into()); }
    Err("nome de porta inválido. Exemplo: COM3".into())
}
fn open(c: &Config) -> Result<Box<dyn SerialPort>, (&'static str, String)> {
    let bad = |m: &str| ("open", m.to_string());
    let path = clean_path(&c.path).map_err(|m| ("open", m))?;
    if !(50..=4_000_000).contains(&c.baud) { return Err(bad("velocidade inválida")); }
    let b = serialport::new(&path, c.baud).timeout(Duration::from_millis(if c.baud < 2400 { 100 } else { 20 }))
        .data_bits(match c.data { 5 => DataBits::Five, 6 => DataBits::Six, 7 => DataBits::Seven, 8 => DataBits::Eight, _ => return Err(bad("bits de dados inválidos")) })
        .parity(match c.parity.as_str() { "none" => Parity::None, "even" => Parity::Even, "odd" => Parity::Odd, _ => return Err(bad("paridade inválida")) })
        .stop_bits(match c.stop { 1 => StopBits::One, 2 => StopBits::Two, _ => return Err(bad("bits de parada inválidos")) })
        .flow_control(match c.flow.as_str() { "none" => FlowControl::None, "hardware" => FlowControl::Hardware, "software" => FlowControl::Software, _ => return Err(bad("controle de fluxo inválido")) });
    let mut p = b.open().map_err(|x| {
        if ports().iter().any(|p| p.path.eq_ignore_ascii_case(&path)) {
            if matches!(x.kind(), serialport::ErrorKind::NoDevice | serialport::ErrorKind::Io(ErrorKind::PermissionDenied)) { ("busy", format!("a porta {path} está em uso ou bloqueada. Feche o outro programa que usa essa porta, como o PuTTY, e tente de novo.")) }
            else { ("open", format!("a porta {path} não aceitou essa configuração: {x}")) }
        } else { ("missing", format!("a porta {path} não foi encontrada. Confira se o cabo está conectado e se o driver dele está instalado.")) }
    })?;
    // muitos cabos e equipamentos só respondem com DTR e RTS ligados
    let _ = p.write_data_terminal_ready(true);
    if c.flow != "hardware" { let _ = p.write_request_to_send(true); }
    Ok(p)
}

/// Fila de envio: pedaços pequenos, com pausa depois de cada linha quando há mais por enviar.
struct Queue { q: VecDeque<u8>, chunk: usize, pause: Duration, hold: Option<Instant> }
impl Queue {
    fn new(baud: u32, pause: u64) -> Self { Queue { q: VecDeque::new(), chunk: (baud as usize / 500).clamp(1, 512), pause: Duration::from_millis(pause.min(5000)), hold: None } }
    fn next(&mut self, now: Instant) -> Vec<u8> {
        if self.hold.is_some_and(|h| now < h) { return vec![]; }
        self.hold = None;
        let n = self.q.iter().take(self.chunk).position(|b| *b == b'\r').map_or(self.chunk.min(self.q.len()), |i| i + 1);
        self.q.iter().take(n).copied().collect()
    }
    fn sent(&mut self, n: usize, now: Instant) {
        let last = self.q.drain(..n).last();
        if last == Some(b'\r') && !self.q.is_empty() { self.hold = Some(now + self.pause); }
    }
}

pub fn start(c: Config, rx: UnboundedReceiver<Input>, sink: Sink, done: Done) {
    std::thread::spawn(move || { let _done = done; run(c, rx, sink); });
}
fn run(c: Config, mut rx: UnboundedReceiver<Input>, sink: Sink) {
    let mut port = match open(&c) { Ok(p) => p, Err((k, m)) => return sink(Event::State(State::Error { kind: k.into(), message: m })) };
    sink(Event::State(State::Connected { host_id: None }));
    let mut q = Queue::new(c.baud, c.pause);
    let mut buf = [0u8; 4096];
    let mut check = Instant::now();
    let mut brk: Option<Instant> = None;
    let lost = 'on: loop {
        loop { match rx.try_recv() {
            Ok(Input::Data(d)) => q.q.extend(d),
            Ok(Input::Text(s)) => q.q.extend(s.into_bytes()),
            Ok(Input::Break) => match port.set_break() {
                Ok(()) => brk = Some(Instant::now() + Duration::from_millis(500)),
                Err(_) => sink(Event::State(State::Notice { text: "esta porta não aceita o sinal Break".into() })),
            },
            Ok(Input::Close) | Err(TryRecvError::Disconnected) => break 'on false,
            Ok(_) => {}
            Err(TryRecvError::Empty) => break,
        } }
        if brk.is_some_and(|t| Instant::now() >= t) { brk = None; let _ = port.clear_break(); }
        if brk.is_none() {
            let out = q.next(Instant::now());
            if !out.is_empty() { match port.write(&out) {
                Ok(n) => q.sent(n, Instant::now()),
                Err(x) if matches!(x.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
                Err(_) => break true,
            } }
        }
        match port.read(&mut buf) {
            Ok(0) => break true,
            Ok(n) => sink(Event::Output(buf[..n].to_vec())),
            // cabo USB arrancado às vezes só parece silêncio: pergunta à porta uma vez por segundo
            Err(x) if matches!(x.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted | ErrorKind::WouldBlock) => if check.elapsed() > Duration::from_secs(1) { check = Instant::now(); if port.bytes_to_read().is_err() { break true; } },
            Err(_) => break true,
        }
    };
    if brk.is_some() { let _ = port.clear_break(); }
    drop(port);
    sink(Event::State(State::Exit { message: if lost { format!("a porta {} foi desconectada", c.path) } else { "porta serial fechada".into() }, lost }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pausa_so_entre_linhas() {
        let mut q = Queue::new(9600, 50);
        let t = Instant::now();
        q.q.extend(b"conf t\rint g0/1\r");
        assert_eq!(q.next(t), b"conf t\r");
        q.sent(7, t);
        assert!(q.next(t + Duration::from_millis(49)).is_empty());
        assert_eq!(q.next(t + Duration::from_millis(50)), b"int g0/1\r");
        q.sent(3, t); // envio parcial continua de onde parou
        assert_eq!(q.next(t), b" g0/1\r");
        q.sent(6, t);
        assert!(q.hold.is_none());
    }
    #[test]
    fn so_aceita_porta() { for p in ["C:\\x.txt", "\\\\srv\\x", "COM", "COMX", "../etc/passwd", ""] { assert!(clean_path(p).is_err(), "{p}"); } }
    #[cfg(unix)]
    #[test]
    fn conversa_com_o_console() {
        use serialport::TTYPort;
        let (mut dev, app) = TTYPort::pair().unwrap();
        let path = app.name().unwrap();
        let s = Sessions::default();
        let (id, rx, done) = s.open();
        let (tx, ev) = std::sync::mpsc::channel();
        let cfg = |path: &str| Config { path: path.into(), baud: 9600, data: 8, parity: "none".into(), stop: 1, flow: "none".into(), pause: 0 };
        drop(app);
        // mantém o lado do equipamento vivo enquanto a porta é aberta
        start(cfg(&path), rx, std::sync::Arc::new(move |e| { let _ = tx.send(e); }), done);
        let next = || ev.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(next(), Event::State(State::Connected { host_id: None })));
        dev.set_timeout(Duration::from_secs(3)).unwrap();
        dev.write_all(b"Switch>").unwrap();
        assert!(matches!(next(), Event::Output(d) if d == b"Switch>"));
        s.send(id, Input::Data(b"enable\r".to_vec())).unwrap();
        let mut b = [0u8; 7];
        dev.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"enable\r");
        drop(dev);
        assert!(matches!(next(), Event::State(State::Exit { lost: true, .. })));
        std::thread::sleep(Duration::from_millis(50));
        assert!(s.send(id, Input::Close).is_err());
        assert_eq!(open(&cfg("/dev/ttyNAOEXISTE")).err().unwrap().0, "missing");
    }
}
