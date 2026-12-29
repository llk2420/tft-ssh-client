//! Observa a saída do equipamento: nome no prompt, login do Telnet, enable e comando depois de entrar.
use regex::Regex;
use std::sync::LazyLock as L;

static ANSI: L<Regex> = L::new(|| Regex::new(r"\x1b\[[0-9;?<>=! ]*[@-~]|\x1b\][^\x07\x1b]*(\x07|\x1b\\)|\x1b[()][A-Za-z0-9]|\x1b[=>78A-Z]|[\x00\x07\x0e\x0f]").unwrap());
static USER: L<Regex> = L::new(|| Regex::new(r"(?i)^[^#>$]{0,30}(user ?name|user|login|usu[aá]rio)(\([^()]{0,20}\))?\s*:\s*$").unwrap());
static PASS: L<Regex> = L::new(|| Regex::new(r"(?i)^[^#>$]{0,40}(password|passcode|senha)[^:]{0,30}:\s*$").unwrap());
static BAD: L<Regex> = L::new(|| Regex::new(r"(?i)(incorrect|invalid|failed|failure|denied|bad (password|secrets)|incorreta|inv[aá]lid)").unwrap());
static PROMPTS: L<Vec<Regex>> = L::new(|| [
    r"^<(?:HRP_[MS])?([\w.\-]{1,63})>$", r"^\[[~*]?([\w.\-]{1,63})\]$", r"^\[[^@\s\]]+@([^\]\r\n]{1,63})\] ?(?:/[\w/ \-]*)?>$",
    r"^RP/\d+/\w+/CPU\d+:([\w.\-]{1,63})#$", r"^\[?[\w.\-]+@([\w.\-]{1,63})[: ][^\r\n]*[#$]$", r"^[\w.\-]+@([\w.\-]{1,63})[>#%]$",
    r"^(?:\* )?([\w\-]{1,63})\.\d+ [#>]$", r"^([A-Za-z][\w.\-]{0,62})(?:\([\w\-]+\))?[#>]$",
].iter().map(|r| Regex::new(r).unwrap()).collect());

pub fn strip_ansi(s: &str) -> String {
    let s = ANSI.replace_all(s, "");
    let mut out = String::with_capacity(s.len());
    for c in s.chars() { if c == '\u{8}' { if !out.ends_with('\n') { out.pop(); } } else { out.push(c); } }
    out
}
pub fn prompt_name(line: &str) -> Option<String> {
    let l = line.trim();
    PROMPTS.iter().find_map(|r| r.captures(l)).map(|c| c[1].trim().to_string())
}

#[derive(Debug, PartialEq, Clone)]
pub enum Act { Send(String), Name(String), AskLogin(Option<String>), Notice(String), LoggedIn }
#[derive(PartialEq, Clone, Copy, Debug)]
enum St { User, Pass, Shell, EnablePass, EnableWait, Done, Idle }

pub struct Watch { tail: String, st: St, user: Option<String>, pass: Option<String>, enable: Option<String>, after: Option<String>, named: bool, asked: bool, seen: usize }
impl Watch {
    pub fn new(telnet: bool, user: Option<String>, pass: Option<String>, enable: Option<String>, after: Option<String>) -> Self {
        Watch { tail: String::new(), st: if telnet { St::User } else { St::Shell }, user, pass, enable, after, named: false, asked: false, seen: 0 }
    }
    /// O usuário digitou: a automação para, para não misturar com o que ele escreve.
    pub fn typed(&mut self) { if self.st != St::Done { self.st = St::Idle; } }
    pub fn set_login(&mut self, user: String, pass: Option<String>, enable: Option<String>, after: Option<String>) -> Vec<Act> {
        (self.user, self.pass, self.enable, self.after, self.st) = (Some(user), pass, enable, after, St::User);
        self.step()
    }
    pub fn feed(&mut self, data: &[u8]) -> Vec<Act> {
        if self.st == St::Done || (self.st == St::Idle && self.named) { return vec![]; }
        self.tail += &strip_ansi(&String::from_utf8_lossy(data));
        self.seen += data.len();
        if self.tail.len() > 4096 { let mut i = self.tail.len() - 2048; while !self.tail.is_char_boundary(i) { i += 1; } self.tail.drain(..i); }
        // sem prompt conhecido depois de muita saída: desiste
        if self.seen > 512 * 1024 { self.st = St::Done; self.named = true; return vec![]; }
        self.step()
    }
    fn step(&mut self) -> Vec<Act> {
        let mut out = vec![];
        let last = self.tail.rsplit(['\n', '\r']).next().unwrap_or("").to_string();
        let prompt = prompt_name(&last);
        if let (Some(n), false) = (&prompt, self.named) {
            self.named = true;
            out.push(Act::Name(n.clone()));
        }
        match self.st {
            St::User | St::Pass => {
                if prompt.is_some() { self.st = St::Shell; out.push(Act::LoggedIn); }
                else if USER.is_match(&last) {
                    let bad = self.st == St::Pass;
                    if bad { self.user = None; self.pass = None; self.asked = false; }
                    if let Some(u) = self.user.clone() { out.push(Act::Send(u)); self.st = St::Pass; self.tail.clear(); }
                    else if !self.asked { self.asked = true; out.push(Act::AskLogin(bad.then(|| "o equipamento recusou o login".into()))); self.st = St::User; }
                } else if PASS.is_match(&last) {
                    if BAD.is_match(&self.tail) { self.pass = None; self.user = None; self.asked = false; }
                    if let Some(p) = self.pass.take() { out.push(Act::Send(p)); self.st = St::Pass; self.tail.clear(); }
                    else if !self.asked { self.asked = true; out.push(Act::AskLogin(None)); self.st = St::User; }
                }
            }
            St::EnablePass if PASS.is_match(&last) => {
                if let Some(p) = self.enable.take() { out.push(Act::Send(p)); self.st = St::EnableWait; self.tail.clear(); }
            }
            St::EnableWait if BAD.is_match(&self.tail) || PASS.is_match(&last) => {
                out.push(Act::Notice("o equipamento recusou a senha do enable; corrija em Configurações, Credenciais".into()));
                self.st = St::Done;
            }
            St::EnablePass | St::EnableWait if prompt.is_some() && last.trim().ends_with('#') => self.st = St::Shell,
            _ => {}
        }
        if self.st == St::Shell && prompt.is_some() {
            let l = last.trim();
            let cisco_user = l.ends_with('>') && !l.starts_with('<') && !l.contains('@') && !l.contains(' ');
            if cisco_user && self.enable.is_some() { out.push(Act::Send("enable".into())); self.st = St::EnablePass; self.tail.clear(); }
            else { if let Some(a) = self.after.take() { out.push(Act::Send(a)); } self.st = St::Done; }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(x: &str) -> Option<String> { Some(x.into()) }
    #[test]
    fn nomes_dos_prompts() {
        for (p, n) in [("R1#", "R1"), ("SW-CORE>", "SW-CORE"), ("<HUAWEI-NE40>", "HUAWEI-NE40"), ("[~PE1]", "PE1"), ("[admin@MikroTik] > ", "MikroTik"),
            ("RP/0/RSP0/CPU0:ASR9K#", "ASR9K"), ("lab@vMX1> ", "vMX1"), ("* X670.1 # ", "X670"), ("user@srv01:~$ ", "srv01"), ("[root@db ~]# ", "db")] {
            assert_eq!(prompt_name(p).as_deref(), Some(n), "{p}");
        }
        for p in ["Password:", "Username: ", "100% ", "-- More --", ""] { assert_eq!(prompt_name(p), None, "{p}"); }
    }
    #[test]
    fn telnet_cisco_com_enable_e_comando() {
        let mut w = Watch::new(true, s("luis"), s("s1"), s("en"), s("show clock"));
        assert_eq!(w.feed(b"\r\nUser Access Verification\r\n\r\nUsername: "), [Act::Send("luis".into())]);
        assert_eq!(w.feed(b"luis\r\nPassword: "), [Act::Send("s1".into())]);
        assert_eq!(w.feed(b"\r\nR1>"), [Act::Name("R1".into()), Act::LoggedIn, Act::Send("enable".into())]);
        assert_eq!(w.feed(b"enable\r\nPassword: "), [Act::Send("en".into())]);
        assert_eq!(w.feed(b"\r\nR1#"), [Act::Send("show clock".into())]);
        assert_eq!(w.feed(b"\r\nUsername: "), []);
    }
    #[test]
    fn senha_recusada_pergunta_de_novo_uma_vez() {
        let mut w = Watch::new(true, s("u"), s("x"), None, None);
        w.feed(b"login: "); w.feed(b"Password: ");
        assert!(matches!(w.feed(b"\r\nLogin incorrect\r\nlogin: ")[..], [Act::AskLogin(Some(_))]));
        assert_eq!(w.feed(b""), []);
        assert_eq!(w.set_login("v".into(), s("y"), None, None), [Act::Send("v".into())]);
    }
    #[test]
    fn quem_digita_manda() {
        let mut w = Watch::new(true, s("u"), s("x"), None, None);
        w.typed();
        assert_eq!(w.feed(b"login: "), []);
        assert_eq!(w.feed(b"\r\nR9>"), [Act::Name("R9".into())]);
    }
    #[test]
    fn huawei_nao_recebe_enable() {
        let mut w = Watch::new(false, None, None, s("en"), None);
        assert_eq!(w.feed(b"\r\n<NE40>"), [Act::Name("NE40".into())]);
    }
}
