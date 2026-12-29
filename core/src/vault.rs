//! Senhas no Cofre do Windows (Gerenciador de Credenciais). Nada de senha no banco.
use crate::Res;

#[cfg(windows)]
mod imp {
    use super::*;
    fn entry(key: &str) -> Res<keyring::Entry> {
        keyring::Entry::new("Sonda", key).map_err(|_| "cofre de senhas do Windows indisponível".into())
    }
    pub fn set(key: &str, value: &str) -> Res<()> {
        entry(key)?.set_password(value).map_err(|_| "não foi possível salvar no cofre do Windows".into())
    }
    pub fn get(key: &str) -> Res<Option<String>> {
        match entry(key)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err("não foi possível ler o cofre do Windows".into()),
        }
    }
    pub fn delete(key: &str) -> Res<()> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("não foi possível apagar do cofre do Windows".into()),
        }
    }
}

/// Fora do Windows (só desenvolvimento e testes) o cofre vive apenas na memória.
#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};
    static MEM: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    pub fn set(key: &str, value: &str) -> Res<()> {
        MEM.lock().unwrap().get_or_insert_with(HashMap::new).insert(key.into(), value.into());
        Ok(())
    }
    pub fn get(key: &str) -> Res<Option<String>> {
        Ok(MEM.lock().unwrap().as_ref().and_then(|m| m.get(key).cloned()))
    }
    pub fn delete(key: &str) -> Res<()> {
        if let Some(m) = MEM.lock().unwrap().as_mut() {
            m.remove(key);
        }
        Ok(())
    }
}
pub use imp::*;

pub const KINDS: [&str; 3] = ["password", "passphrase", "enable"];
pub fn key(secret_ref: &str, kind: &str) -> String {
    format!("{secret_ref}:{kind}")
}
