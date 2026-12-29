use super::{icmp::{probe, Reply}, Term};
use crate::Res;
use std::{collections::HashMap, net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs}, sync::{mpsc, Arc, Mutex}, time::{Duration, Instant}};

pub const HELP: &str = "\
\x1b[1mping\x1b[0m <host>             4 pacotes. -t sem parar, -n 10 quantidade, -l 1400 tamanho, -w 1000 espera em ms
\x1b[1mtracert\x1b[0m <host>          caminho até o destino. -d sem nomes, -h 20 máximo de saltos, -w espera em ms
\x1b[1mmtr\x1b[0m <host>              caminho ao vivo com perda e latência por salto. -d sem nomes, -c 100 rodadas, -h saltos
\x1b[1mporta\x1b[0m <host> <portas>   testa TCP em IP público ou de LAN. Ex.: porta 10.0.0.1 22,80,8000-8010
                         -t repete sem parar, -w 3000 espera em ms
\x1b[1mdns\x1b[0m <nome ou IP>        resolve o nome ou descobre o nome do IP
\x1b[1mip\x1b[0m                      endereços deste computador
\x1b[1mlimpar\x1b[0m, \x1b[1msair\x1b[0m            -4 ou -6 escolhe IPv4 ou IPv6
\x1b[90mCtrl+C (ou q) para o comando. Setas repetem os anteriores.\x1b[0m
";

struct Args { pos: Vec<String>, flags: HashMap<char, String> }
/// `with` pede valor; `bare` não.
fn args(a: &[&str], with: &str, bare: &str) -> Res<Args> {
    let mut r = Args { pos: vec![], flags: HashMap::new() };
    let mut it = a.iter();
    while let Some(x) = it.next() {
        let f = x.strip_prefix(['-', '/']).filter(|f| f.chars().count() == 1).and_then(|f| f.chars().next()).map(|c| c.to_ascii_lowercase());
        match f {
            Some(c) if with.contains(c) => { let v = it.next().ok_or(format!("falta o valor depois de -{c}"))?; r.flags.insert(c, v.to_string()); }
            Some(c) if bare.contains(c) || c == '4' || c == '6' => { r.flags.insert(c, String::new()); }
            None if !x.starts_with('-') => r.pos.push(x.to_string()),
            _ => return Err(format!("não conheço a opção {x}. Digite ajuda.")),
        }
    }
    Ok(r)
}
impl Args {
    fn on(&self, c: char) -> bool { self.flags.contains_key(&c) }
    fn num(&self, c: char, default: u64, min: u64, max: u64) -> Res<u64> {
        match self.flags.get(&c) { None => Ok(default), Some(v) => v.parse().ok().filter(|n| (min..=max).contains(n)).ok_or(format!("-{c} aceita de {min} a {max}")) }
    }
    fn host(&self) -> Res<String> {
        let h = self.pos.first().ok_or("informe o host ou IP. Ex.: 8.8.8.8")?;
        // aceita um endereço colado do navegador
        let h = h.split("://").last().unwrap_or(h).split('/').next().unwrap_or(h);
        Ok(h.trim_matches(['[', ']']).into())
    }
    fn resolve(&self, h: &str) -> Res<IpAddr> { resolve(h, self.on('4'), self.on('6')) }
}
pub fn resolve(h: &str, v4: bool, v6: bool) -> Res<IpAddr> {
    if let Ok(i) = h.parse() { return Ok(i); }
    let l: Vec<IpAddr> = (h, 0).to_socket_addrs().map_err(|_| format!("não encontrei o endereço “{h}”"))?.map(|s| s.ip()).collect();
    if v6 { return l.iter().find(|i| i.is_ipv6()).copied().ok_or(format!("“{h}” não tem IPv6")); }
    let four = l.iter().find(|i| i.is_ipv4()).copied();
    if v4 { return four.ok_or(format!("“{h}” não tem IPv4")); }
    four.or(l.first().copied()).ok_or(format!("não encontrei o endereço “{h}”"))
}
/// Nome do IP, sem esperar demais: DNS reverso de rede privada costuma demorar.
fn reverse(ip: IpAddr, wait: Duration) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || { let _ = tx.send(dns_lookup::lookup_addr(&ip).ok()); });
    rx.recv_timeout(wait).ok().flatten().filter(|n| *n != ip.to_string())
}
fn title(h: &str, ip: IpAddr) -> String { if h == ip.to_string() { h.into() } else { format!("{h} [{ip}]") } }
fn ms(v: f64) -> String { if v < 10.0 { format!("{v:.1}").replace('.', ",") } else { format!("{v:.0}") } }
fn paint(v: f64, s: String) -> String { let c = if v < 50.0 { 32 } else if v < 150.0 { 33 } else { 31 }; format!("\x1b[{c}m{s}\x1b[0m") }
fn icmp_error(c: u32) -> String {
    match c { 11001 | 11002 | 11003 | 1231 | 1232 => "sem rota para o destino".into(), 5 => "o Windows negou o envio".into(), 11050 => "falha geral: confira se a rede está conectada".into(), c => format!("falha ao enviar (código {c})") }
}

pub fn ping(a: &[&str], t: &Term) -> Res<()> {
    let a = args(a, "nlwi", "ta")?;
    let h = a.host()?;
    let (size, wait, ttl) = (a.num('l', 32, 0, 65000)? as usize, a.num('w', 4000, 10, 60000)?, a.num('i', 128, 1, 255)? as u8);
    let count = if a.on('t') { u64::MAX } else { a.num('n', 4, 1, 1_000_000)? };
    let ip = a.resolve(&h)?;
    t.line(format!("Ping em {} com {size} bytes{}", title(&h, ip), if a.on('t') { ", Ctrl+C para parar" } else { "" }));
    let (mut sent, mut ok) = (0u64, vec![]);
    while sent < count && !t.stopped() {
        let start = Instant::now();
        let r = probe(ip, ttl, Duration::from_millis(wait), size);
        if t.stopped() && r == Reply::Timeout { break; }
        sent += 1;
        match r {
            Reply::Echo { from, ms: v, ttl } => { ok.push(v); t.line(format!("Resposta de {from}: tempo={} {}", paint(v, format!("{} ms", ms(v))), ttl.map(|x| format!("TTL={x}")).unwrap_or_default())); }
            Reply::Expired { from, .. } => t.line(format!("\x1b[33mTTL expirou em {from}\x1b[0m")),
            Reply::Unreachable { from, why } => t.line(format!("\x1b[31mResposta de {from}: {why}\x1b[0m")),
            Reply::Timeout => t.line("\x1b[31mSem resposta (tempo esgotado)\x1b[0m"),
            Reply::Error(c) => t.line(format!("\x1b[31m{}\x1b[0m", icmp_error(c))),
        }
        if sent < count { t.sleep(Duration::from_secs(1).saturating_sub(start.elapsed())); }
    }
    if sent == 0 { return Ok(()); }
    let lost = sent - ok.len() as u64;
    let pct = lost as f64 * 100.0 / sent as f64;
    t.line(format!("\nEnviados {sent}, recebidos {}, perdidos {lost} (\x1b[{}m{pct:.0}% de perda\x1b[0m)", ok.len(), if lost == 0 { 32 } else { 31 }));
    if !ok.is_empty() {
        let (min, max) = ok.iter().fold((f64::MAX, 0f64), |(a, b), v| (a.min(*v), b.max(*v)));
        t.line(format!("Mínimo {} ms, máximo {} ms, média {} ms", ms(min), ms(max), ms(ok.iter().sum::<f64>() / ok.len() as f64)));
    }
    t.line("");
    Ok(())
}

pub fn tracert(a: &[&str], t: &Term) -> Res<()> {
    let a = args(a, "hw", "dn")?;
    let h = a.host()?;
    let (max, wait) = (a.num('h', 30, 1, 64)? as u8, Duration::from_millis(a.num('w', 2000, 10, 60000)?));
    let names = !a.on('d') && !a.on('n');
    let ip = a.resolve(&h)?;
    t.line(format!("Caminho até {}, no máximo {max} saltos\n", title(&h, ip)));
    for ttl in 1..=max {
        t.put(&format!("{ttl:>3} "));
        let (mut from, mut end) = (None, false);
        for _ in 0..3 {
            if t.stopped() { t.line("  interrompido\n"); return Ok(()); }
            match probe(ip, ttl, wait, 32) {
                Reply::Echo { from: f, ms: v, .. } => { from = Some(f); end = true; t.put(&paint(v, format!("{:>7} ms", ms(v)))); }
                Reply::Expired { from: f, ms: v } => { from = Some(f); t.put(&paint(v, format!("{:>7} ms", ms(v)))); }
                Reply::Unreachable { from: f, why } => { t.line(format!("  {f}: {why}\n")); return Ok(()); }
                Reply::Timeout => t.put("       *  "),
                Reply::Error(c) => { t.line(format!("  {}", icmp_error(c))); return Ok(()); }
            }
        }
        match from {
            Some(f) => { let n = if names { reverse(f, Duration::from_millis(1500)) } else { None }; t.line(format!("  {}", n.map(|n| format!("{n} [{f}]")).unwrap_or(f.to_string()))); }
            None => t.line("  sem resposta"),
        }
        if end { t.line("\nChegou ao destino.\n"); return Ok(()); }
    }
    t.line(format!("\nNão chegou ao destino em {max} saltos.\n"));
    Ok(())
}

#[derive(Default, Clone)]
struct Hop { from: Option<IpAddr>, sent: u32, got: u32, last: f64, best: f64, worst: f64, mean: f64, m2: f64 }
impl Hop {
    fn add(&mut self, r: &Reply) {
        self.sent += 1;
        let (f, v) = match r { Reply::Echo { from, ms, .. } | Reply::Expired { from, ms } => (*from, *ms), Reply::Unreachable { from, .. } => { self.from = Some(*from); return } _ => return };
        self.from = Some(f);
        self.got += 1;
        self.last = v;
        self.best = if self.got == 1 { v } else { self.best.min(v) };
        self.worst = self.worst.max(v);
        let d = v - self.mean;
        self.mean += d / self.got as f64;
        self.m2 += d * (v - self.mean);
    }
    fn loss(&self) -> f64 { if self.sent == 0 { 0.0 } else { (self.sent - self.got) as f64 * 100.0 / self.sent as f64 } }
    fn dev(&self) -> f64 { if self.got < 2 { 0.0 } else { (self.m2 / (self.got - 1) as f64).sqrt() } }
}
fn cut(s: &str, n: usize) -> String { if s.chars().count() <= n { format!("{s:<n$}") } else { format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>()) } }
fn table(head: &str, hops: &[Hop], names: &HashMap<IpAddr, Option<String>>, cols: usize) -> Vec<String> {
    let w = cols.saturating_sub(4 + 53).clamp(15, 60);
    let mut v = vec![head.to_string(), String::new(), format!("\x1b[7m {:>2} {:<w$}{:>7}{:>6}{:>8}{:>8}{:>8}{:>8}{:>7}\x1b[0m", "#", "Salto", "Perda", "Env", "Último", "Média", "Melhor", "Pior", "Desv")];
    for (i, h) in hops.iter().enumerate() {
        let name = match h.from { None => "sem resposta".into(), Some(ip) => match names.get(&ip) { Some(Some(n)) if w >= 34 => format!("{n} ({ip})"), Some(Some(n)) => n.clone(), _ => ip.to_string() } };
        let l = h.loss();
        let loss = format!("\x1b[{}m{:>7}\x1b[0m", if l == 0.0 { 32 } else if l < 10.0 { 33 } else { 31 }, format!("{l:.0}%"));
        let n = |v: f64| if h.got == 0 { "-".into() } else { ms(v) };
        v.push(format!(" {:>2} {}{loss}{:>6}{:>8}{:>8}{:>8}{:>8}{:>7}", i + 1, cut(&name, w), h.sent, n(h.last), n(h.mean), n(h.best), n(h.worst), n(h.dev())));
    }
    v
}
pub fn mtr(a: &[&str], t: &Term) -> Res<()> {
    let a = args(a, "chw", "dn")?;
    let h = a.host()?;
    let (rounds, max, wait) = (a.num('c', u64::MAX, 1, u64::MAX)?, a.num('h', 30, 1, 64)? as usize, Duration::from_millis(a.num('w', 1000, 10, 10000)?));
    let want = !a.on('d') && !a.on('n');
    let ip = a.resolve(&h)?;
    let names: Arc<Mutex<HashMap<IpAddr, Option<String>>>> = Default::default();
    let (mut hops, mut len, mut n) = (vec![Hop::default(); max], max, 0u64);
    // a tabela é desenhada na tela alternativa para não sujar a rolagem
    t.put("\x1b[?1049h\x1b[?25l\x1b[2J");
    let head = |n: u64, live: bool| format!("\x1b[1mmtr\x1b[0m {}   rodada {n}{}", title(&h, ip), if live { "   \x1b[90mq ou Ctrl+C para parar\x1b[0m" } else { "" });
    while n < rounds && !t.stopped() {
        let start = Instant::now();
        let r: Vec<Reply> = std::thread::scope(|s| {
            let v: Vec<_> = (0..len).map(|i| s.spawn(move || { std::thread::sleep(Duration::from_millis(i as u64 * 8)); probe(ip, i as u8 + 1, wait, 32) })).collect();
            v.into_iter().map(|j| j.join().unwrap_or(Reply::Timeout)).collect()
        });
        if t.stopped() && n > 0 { break; }
        if let Some(Reply::Error(c)) = r.first() { t.put("\x1b[?25h\x1b[?1049l"); return Err(icmp_error(*c)); }
        n += 1;
        if let Some(i) = r.iter().position(|r| matches!(r, Reply::Echo { .. }) || matches!(r, Reply::Unreachable { from, .. } if *from == ip)) { len = i + 1; }
        for (h, r) in hops.iter_mut().zip(&r).take(len) { h.add(r); }
        if want { for f in hops[..len].iter().filter_map(|h| h.from) {
            if names.lock().unwrap().contains_key(&f) { continue; }
            names.lock().unwrap().insert(f, None);
            let names = names.clone();
            std::thread::spawn(move || { let r = reverse(f, Duration::from_secs(8)); names.lock().unwrap().insert(f, r); });
        } }
        // enquanto o destino não responde, mostra até o último salto conhecido
        let shown = hops[..len].iter().rposition(|h| h.from.is_some()).map_or(1, |i| (i + 2).min(len));
        let rows = t.rows.load(std::sync::atomic::Ordering::SeqCst).max(6) as usize;
        let l = table(&head(n, true), &hops[..shown], &names.lock().unwrap(), t.cols.load(std::sync::atomic::Ordering::SeqCst) as usize);
        t.put(&format!("\x1b[H{}\x1b[K\x1b[J", l[..l.len().min(rows - 1)].join("\x1b[K\n")));
        if n < rounds { t.sleep(Duration::from_secs(1).saturating_sub(start.elapsed())); }
    }
    t.put("\x1b[?25h\x1b[?1049l");
    let shown = hops[..len].iter().rposition(|h| h.from.is_some()).map_or(1, |i| (i + 2).min(len));
    for l in table(&head(n, false), &hops[..shown], &names.lock().unwrap(), t.cols.load(std::sync::atomic::Ordering::SeqCst) as usize) { t.line(l); }
    t.line("\n\x1b[90mPerda só em um salto do meio costuma ser o roteador limitando resposta. Perda que continua até o destino é problema de verdade.\x1b[0m\n");
    Ok(())
}

fn ports(s: &[String]) -> Res<Vec<u16>> {
    let mut v = vec![];
    for p in s.iter().flat_map(|s| s.split(',')).filter(|s| !s.is_empty()) {
        let bad = || format!("porta “{p}” inválida: use de 1 a 65535");
        let one = |x: &str| x.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(bad);
        match p.split_once('-') { Some((a, b)) => { let (a, b) = (one(a)?, one(b)?); if a > b { return Err(bad()); } v.extend(a..=b); } None => v.push(one(p)?) }
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(*p));
    if v.is_empty() { return Err("informe a porta. Ex.: porta 10.0.0.1 22,443".into()); }
    if v.len() > 1024 { return Err("no máximo 1024 portas por vez".into()); }
    Ok(v)
}
fn service(p: u16) -> &'static str {
    match p { 21 => "FTP", 22 => "SSH", 23 => "Telnet", 25 => "SMTP", 53 => "DNS", 80 => "HTTP", 110 => "POP3", 143 => "IMAP", 179 => "BGP", 389 => "LDAP", 443 => "HTTPS", 445 => "SMB", 465 | 587 => "SMTP seguro", 993 => "IMAP seguro", 1433 => "SQL Server", 1521 => "Oracle", 1723 => "PPTP", 3306 => "MySQL", 3389 => "Área de Trabalho Remota", 5432 => "PostgreSQL", 5900 => "VNC", 6379 => "Redis", 8080 => "HTTP alternativo", 8291 => "WinBox", 8443 => "HTTPS alternativo", 8728 | 8729 => "API MikroTik", _ => "" }
}
#[derive(PartialEq, Clone, Copy)]
enum Port { Open(f64), Refused, Silent, Error }
fn try_port(ip: IpAddr, p: u16, wait: Duration) -> Port {
    let s = Instant::now();
    match TcpStream::connect_timeout(&SocketAddr::new(ip, p), wait) {
        Ok(_) => Port::Open(s.elapsed().as_secs_f64() * 1000.0),
        Err(x) => match x.kind() { std::io::ErrorKind::ConnectionRefused => Port::Refused, std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => Port::Silent, _ => Port::Error },
    }
}
pub fn port(a: &[&str], t: &Term) -> Res<()> {
    let mut a = args(a, "w", "t")?;
    let mut h = a.host()?;
    if a.pos.len() == 1 { if let Some((x, p)) = h.clone().rsplit_once(':').filter(|(x, _)| !x.contains(':')) { h = x.into(); a.pos.push(p.into()); } }
    let list = ports(&a.pos[1..])?;
    // o Windows leva cerca de 2 s para avisar que a porta foi recusada; menos que isso confundiria com “sem resposta”
    let wait = Duration::from_millis(a.num('w', 3000, 100, 30000)?);
    let ip = a.resolve(&h)?;
    let show = |p: u16, r: Port| {
        let s = service(p);
        let s = if s.is_empty() { format!("{p:>5}") } else { format!("{p:>5} {s}") };
        t.line(format!("  {s:<30} {}", match r { Port::Open(v) => format!("\x1b[32maberta\x1b[0m   {} ms", ms(v)), Port::Refused => "\x1b[31mfechada\x1b[0m  (o host respondeu recusando)".into(), Port::Silent => "\x1b[33msem resposta\x1b[0m  (firewall, NAT ou host desligado)".into(), Port::Error => "\x1b[31minacessível\x1b[0m  (sem rota até o host)".into() }));
    };
    if a.on('t') {
        if list.len() > 1 { return Err("com -t teste uma porta por vez".into()); }
        t.line(format!("Testando {} na porta {}, Ctrl+C para parar", title(&h, ip), list[0]));
        let (mut n, mut ok) = (0, 0);
        while !t.stopped() { let s = Instant::now(); let r = try_port(ip, list[0], wait); n += 1; if matches!(r, Port::Open(_)) { ok += 1; } show(list[0], r); t.sleep(Duration::from_secs(1).saturating_sub(s.elapsed())); }
        t.line(format!("\n{n} testes, {ok} com a porta aberta\n"));
        return Ok(());
    }
    t.line(format!("Testando {} porta{} TCP em {}", list.len(), if list.len() > 1 { "s" } else { "" }, title(&h, ip)));
    let mut all = vec![];
    for c in list.chunks(64) {
        if t.stopped() { break; }
        let r: Vec<Port> = std::thread::scope(|s| { let v: Vec<_> = c.iter().map(|p| s.spawn(move || try_port(ip, *p, wait))).collect(); v.into_iter().map(|j| j.join().unwrap_or(Port::Error)).collect() });
        for (p, r) in c.iter().zip(r) { if list.len() <= 32 || matches!(r, Port::Open(_)) { show(*p, r); } all.push(r); }
    }
    let n = |f: fn(&Port) -> bool| all.iter().filter(|r| f(r)).count();
    if all.len() > 1 { t.line(format!("\n{} abertas, {} fechadas, {} sem resposta", n(|r| matches!(r, Port::Open(_))), n(|r| *r == Port::Refused), n(|r| matches!(r, Port::Silent | Port::Error)))); }
    t.line("");
    Ok(())
}
pub fn dns(a: &[&str], t: &Term) -> Res<()> {
    let h = args(a, "", "")?.host()?;
    if let Ok(ip) = h.parse::<IpAddr>() {
        t.line(match reverse(ip, Duration::from_secs(8)) { Some(n) => format!("{ip}  {n}"), None => format!("{ip} não tem nome no DNS reverso") });
    } else {
        let mut l: Vec<IpAddr> = (h.as_str(), 0).to_socket_addrs().map_err(|_| format!("não encontrei o endereço “{h}”"))?.map(|s| s.ip()).collect();
        l.sort(); l.dedup();
        for i in l { t.line(format!("{h}  {i}")); }
    }
    t.line("");
    Ok(())
}
pub fn ip(t: &Term) -> Res<()> {
    for i in if_addrs::get_if_addrs().map_err(|_| "não foi possível listar as placas de rede")? {
        if i.is_loopback() { continue; }
        let mask = match &i.addr { if_addrs::IfAddr::V4(v) => format!("/{}", u32::from(v.netmask).count_ones()), if_addrs::IfAddr::V6(_) => String::new() };
        t.line(format!("  {:<42} {}", format!("{}{mask}", i.ip()), i.name));
    }
    t.line("");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Event;
    fn run(line: &str) -> String {
        let o: Arc<Mutex<Vec<u8>>> = Default::default();
        let c = o.clone();
        let t = Term::new(Arc::new(move |e| if let Event::Output(d) = e { c.lock().unwrap().extend(d) }), 100, 30);
        if let Err(m) = super::super::exec(line, &t) { t.line(m); }
        let s = String::from_utf8(o.lock().unwrap().clone()).unwrap();
        crate::watch::strip_ansi(&s)
    }
    #[test]
    fn portas_aberta_e_fechada() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let closed = { let x = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); x.local_addr().unwrap().port() };
        let s = run(&format!("porta 127.0.0.1 {p},{closed}"));
        assert!(s.contains("1 abertas, 1 fechadas, 0 sem resposta"), "{s}");
        assert!(run(&format!("porta 127.0.0.1:{p}")).contains("aberta"));
    }
    #[test]
    fn erros_de_uso() {
        assert!(run("ping").contains("informe o host"));
        assert!(run("porta 127.0.0.1").contains("informe a porta"));
        assert!(run("porta 127.0.0.1 0").contains("inválida"));
        assert!(run("ping 127.0.0.1 -z").contains("não conheço a opção"));
        assert!(run("xyz").contains("ajuda"));
    }
    #[test]
    fn ping_no_proprio_computador() {
        let s = run("ping 127.0.0.1 -n 2");
        assert!(s.contains("Resposta de 127.0.0.1") && s.contains("Enviados 2, recebidos 2, perdidos 0"), "{s}");
    }
    #[test]
    fn mtr_e_tracert_no_proprio_computador() {
        let s = run("mtr 127.0.0.1 -c 2 -d");
        assert!(s.contains("127.0.0.1") && s.contains("0%"), "{s}");
        assert!(run("tracert -d 127.0.0.1").contains("Chegou ao destino"));
    }
    #[test]
    fn estatistica_do_salto() {
        let ip: IpAddr = "10.0.0.1".parse().unwrap();
        let mut h = Hop::default();
        for v in [10.0, 20.0, 30.0] { h.add(&Reply::Expired { from: ip, ms: v }); }
        h.add(&Reply::Timeout);
        assert_eq!((h.loss(), h.mean, h.best, h.worst, h.dev()), (25.0, 20.0, 10.0, 30.0, 10.0));
    }
}
