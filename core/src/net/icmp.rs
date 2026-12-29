//! Uma sonda ICMP com TTL. No Windows usa a API do sistema: não precisa de administrador nem do ping.exe.
use std::{net::IpAddr, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply { Echo { from: IpAddr, ms: f64, ttl: Option<u8> }, Expired { from: IpAddr, ms: f64 }, Unreachable { from: IpAddr, why: &'static str }, Timeout, Error(u32) }

#[cfg(windows)]
pub fn probe(to: IpAddr, ttl: u8, timeout: Duration, size: usize) -> Reply {
    use std::{net::{Ipv4Addr, Ipv6Addr}, ptr::null, time::Instant};
    use windows_sys::Win32::{Foundation::{GetLastError, INVALID_HANDLE_VALUE}, NetworkManagement::IpHelper::*, Networking::WinSock::{AF_INET6, SOCKADDR_IN6}};
    let data: Vec<u8> = (0..size).map(|i| b'a' + (i % 23) as u8).collect();
    let wait = timeout.as_millis() as u32;
    // u64 garante o alinhamento que a API espera
    let mut buf = vec![0u64; (size + 256) / 8 + 1];
    let len = (buf.len() * 8) as u32;
    let opt = IP_OPTION_INFORMATION { Ttl: ttl, Tos: 0, Flags: 0, OptionsSize: 0, OptionsData: std::ptr::null_mut() };
    let status = |s: u32, from: IpAddr, ms: f64, rttl: Option<u8>| match s {
        0 => Reply::Echo { from, ms, ttl: rttl },
        11013 | 11014 => Reply::Expired { from, ms },
        11002 => Reply::Unreachable { from, why: "rede inacessível" },
        11003 => Reply::Unreachable { from, why: "host inacessível" },
        11004 => Reply::Unreachable { from, why: "protocolo inacessível ou bloqueado" },
        11005 => Reply::Unreachable { from, why: "porta inacessível" },
        11009 => Reply::Unreachable { from, why: "pacote grande demais" },
        11010 => Reply::Timeout,
        s => Reply::Error(s),
    };
    unsafe {
        match to {
            IpAddr::V4(a) => {
                let h = IcmpCreateFile();
                if h == INVALID_HANDLE_VALUE { return Reply::Error(GetLastError()); }
                let t = Instant::now();
                let n = IcmpSendEcho(h, u32::from_ne_bytes(a.octets()), data.as_ptr().cast(), size as u16, &opt, buf.as_mut_ptr().cast(), len, wait);
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                let err = GetLastError();
                IcmpCloseHandle(h);
                if n == 0 { return status(if err == 0 { 11010 } else { err }, to, ms, None); }
                let r = &*(buf.as_ptr() as *const ICMP_ECHO_REPLY);
                status(r.Status, Ipv4Addr::from(r.Address.to_ne_bytes()).into(), ms, Some(r.Options.Ttl))
            }
            IpAddr::V6(a) => {
                let h = Icmp6CreateFile();
                if h == INVALID_HANDLE_VALUE { return Reply::Error(GetLastError()); }
                let mut src: SOCKADDR_IN6 = std::mem::zeroed();
                src.sin6_family = AF_INET6;
                let mut dst = src;
                dst.sin6_addr.u.Byte = a.octets();
                let t = Instant::now();
                let n = Icmp6SendEcho2(h, std::ptr::null_mut(), None, null(), &src, &dst, data.as_ptr().cast(), size as u16, &opt, buf.as_mut_ptr().cast(), len, wait);
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                let err = GetLastError();
                IcmpCloseHandle(h);
                if n == 0 { return status(if err == 0 { 11010 } else { err }, to, ms, None); }
                // ICMPV6_ECHO_REPLY: porta(2) flowinfo(4) endereço(16) escopo(4) alinhado em 28, depois Status(4)
                let b = std::slice::from_raw_parts(buf.as_ptr() as *const u8, 36);
                let from = Ipv6Addr::from(<[u8; 16]>::try_from(&b[6..22]).unwrap());
                status(u32::from_ne_bytes(b[28..32].try_into().unwrap()), from.into(), ms, None)
            }
        }
    }
}

/// Fora do Windows (só desenvolvimento) usa o ping do sistema.
#[cfg(not(windows))]
pub fn probe(to: IpAddr, ttl: u8, timeout: Duration, size: usize) -> Reply {
    let o = std::process::Command::new("ping").args(["-n", "-c1", "-t", &ttl.to_string(), "-W", &format!("{:.2}", timeout.as_secs_f64()), "-s", &size.to_string(), &to.to_string()]).env("LC_ALL", "C").output();
    let Ok(o) = o else { return Reply::Error(0) };
    let t = String::from_utf8_lossy(&o.stdout).to_string();
    let after = |l: &str, k: &str| l.split(k).nth(1).map(|s| s.split([' ', '\n']).next().unwrap_or("").trim_end_matches(':').to_string());
    for l in t.lines() {
        if l.contains("time=") {
            return Reply::Echo { from: to, ms: after(l, "time=").and_then(|s| s.parse().ok()).unwrap_or(0.0), ttl: after(l, "ttl=").and_then(|s| s.parse().ok()) };
        }
        if let Some(f) = after(l, "From ").and_then(|s| s.parse().ok()) {
            if l.contains("exceeded") { return Reply::Expired { from: f, ms: 0.4 }; }
            return Reply::Unreachable { from: f, why: "host inacessível" };
        }
    }
    Reply::Timeout
}
