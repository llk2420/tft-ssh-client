//! Roda um comando do terminal de rede: cargo run --example rede -- ping 8.8.8.8
use std::{io::Write, sync::Arc};
fn main() {
    let t = sonda_core::net::Term::new(Arc::new(|e| if let sonda_core::session::Event::Output(d) = e { let _ = std::io::stdout().write_all(&d); }), 110, 30);
    if let Err(m) = sonda_core::net::exec(&std::env::args().skip(1).collect::<Vec<_>>().join(" "), &t) { println!("{m}"); }
}
