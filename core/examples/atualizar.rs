//! Consulta a versão publicada: cargo run --example atualizar -- [endereço] (código de acesso em TFT_TOKEN)
use sonda_core::update::*;
fn main() {
    let base = std::env::args().nth(1).unwrap_or(SOURCE.into());
    let s = Source::new(&base, std::env::var("TFT_TOKEN").ok()).unwrap();
    match s.manifest() { Ok(m) => { println!("{m:?}"); println!("{:?}", s.download(&m.instalador, |_, _| {}).map(|d| d.len())); } Err(m) => println!("erro: {m}") }
}
