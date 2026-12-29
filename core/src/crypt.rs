//! Arquivos exportados (senha do arquivo + Argon2id) e blocos do histórico (chave no cofre).
use crate::{e, Res};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};

const MAGIC: &[u8; 7] = b"SONDA1\0";

fn derive(password: &str, salt: &[u8]) -> Res<[u8; 32]> {
    let p = Params::new(64 * 1024, 3, 1, Some(32)).map_err(e)?;
    let mut k = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
        .hash_password_into(password.as_bytes(), salt, &mut k)
        .map_err(e)?;
    Ok(k)
}
fn rnd<const N: usize>() -> Res<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(e)?;
    Ok(b)
}
pub fn new_key() -> Res<[u8; 32]> {
    rnd::<32>()
}

/// `kind`: 'S' sessões, 'C' credenciais. Entra na autenticação para um não passar pelo outro.
pub fn seal_file(kind: u8, password: &str, plain: &[u8]) -> Res<Vec<u8>> {
    if password.chars().count() < 12 {
        return Err("a senha do arquivo precisa de pelo menos 12 caracteres".into());
    }
    let salt = rnd::<16>()?;
    let key = derive(password, &salt)?;
    let mut out = MAGIC.to_vec();
    out.push(kind);
    out.extend_from_slice(&salt);
    let sealed = seal(&key, &out.clone(), plain)?;
    out.extend_from_slice(&sealed);
    Ok(out)
}
pub fn is_file(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}
pub fn open_file(kind: u8, password: &str, data: &[u8]) -> Res<Vec<u8>> {
    let head = MAGIC.len() + 1 + 16;
    if !is_file(data) || data.len() < head + 24 + 16 {
        return Err("este não é um arquivo exportado pelo TFT SSH Client".into());
    }
    if data[MAGIC.len()] != kind {
        return Err("o arquivo é de outro tipo (sessões e credenciais são separados)".into());
    }
    let key = derive(password, &data[MAGIC.len() + 1..head])?;
    open(&key, &data[..head], &data[head..]).map_err(|_| "senha do arquivo incorreta ou arquivo alterado".into())
}

pub fn seal(key: &[u8; 32], aad: &[u8], plain: &[u8]) -> Res<Vec<u8>> {
    let nonce = rnd::<24>()?;
    let ct = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
        .map_err(|_| "falha ao criptografar".to_string())?;
    let mut out = nonce.to_vec();
    out.extend(ct);
    Ok(out)
}
pub fn open(key: &[u8; 32], aad: &[u8], data: &[u8]) -> Res<Vec<u8>> {
    if data.len() < 40 {
        return Err("bloco cortado".into());
    }
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(&data[..24]), Payload { msg: &data[24..], aad })
        .map_err(|_| "bloco alterado".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arquivo_vai_e_volta_e_recusa_senha_errada() {
        let f = seal_file(b'C', "uma senha comprida", b"segredo").unwrap();
        assert!(!f.windows(7).any(|w| w == b"segredo"));
        assert_eq!(open_file(b'C', "uma senha comprida", &f).unwrap(), b"segredo");
        assert!(open_file(b'C', "outra senha comprida", &f).is_err());
        assert!(open_file(b'S', "uma senha comprida", &f).is_err());
        assert!(seal_file(b'C', "curta", b"x").is_err());
    }
}
