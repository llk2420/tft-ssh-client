//! Núcleo do TFT SSH Client: conexões, rede, banco e cofre. Não depende da interface.
pub mod crypt;
pub mod db;
pub mod history;
pub mod import;
pub mod local;
pub mod serial;
pub mod net;
pub mod session;
pub mod ssh;
pub mod telnet;
pub mod update;
pub mod vault;
pub mod watch;

pub type Res<T> = Result<T, String>;
pub fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
pub fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("gerador aleatório do sistema");
    b.iter().map(|x| format!("{x:02x}")).collect()
}
