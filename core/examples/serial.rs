//! Lista as portas, ou envia um texto e mostra a resposta: cargo run --example serial -- COM3 9600 "show version"
use sonda_core::{serial::*, session::*};
use std::{io::Write, sync::Arc, time::Duration};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 3 { for p in ports() { println!("{}", p.label); } return; }
    let s = Sessions::default();
    let (id, rx, done) = s.open();
    start(Config { path: a[0].clone(), baud: a[1].parse().unwrap(), data: 8, parity: "none".into(), stop: 1, flow: "none".into(), pause: 50 }, rx,
        Arc::new(|e| match e { Event::Output(d) => { let _ = std::io::stdout().write_all(&d); } Event::State(s) => println!("[{s:?}]") }), done);
    for t in &a[2..] { std::thread::sleep(Duration::from_millis(700)); let _ = if t == "break" { s.send(id, Input::Break) } else { s.send(id, Input::Data(format!("{t}\r").into_bytes())) }; }
    std::thread::sleep(Duration::from_millis(2000));
    let _ = s.send(id, Input::Close);
    std::thread::sleep(Duration::from_millis(300));
}
