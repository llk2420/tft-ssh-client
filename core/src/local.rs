//! PowerShell, cmd e WSL dentro da janela.
use crate::{e, session::*, Res};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::io::{Read, Write};
use tokio::sync::mpsc::UnboundedReceiver;

fn command(shell: &str) -> Res<CommandBuilder> {
    #[cfg(windows)]
    let mut c = {
        let sys = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into());
        match shell {
            "powershell" => { let mut c = CommandBuilder::new(format!("{sys}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")); c.arg("-NoLogo"); c }
            "cmd" => CommandBuilder::new(format!("{sys}\\System32\\cmd.exe")),
            "wsl" => CommandBuilder::new(format!("{sys}\\System32\\wsl.exe")),
            _ => return Err("terminal desconhecido".into()),
        }
    };
    #[cfg(not(windows))]
    let mut c = { let _ = shell; let mut c = CommandBuilder::new("bash"); c.env("TERM", "xterm-256color"); c };
    if let Ok(h) = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) { c.cwd(h); }
    Ok(c)
}
pub fn start(shell: &str, cols: u16, rows: u16, mut rx: UnboundedReceiver<Input>, sink: Sink, done: Done) -> Res<()> {
    let size = |c, r| PtySize { cols: c, rows: r, pixel_width: 0, pixel_height: 0 };
    let pair = native_pty_system().openpty(size(cols, rows)).map_err(e)?;
    let mut child = pair.slave.spawn_command(command(shell)?).map_err(|_| if shell == "wsl" { "o WSL não está instalado neste Windows".to_string() } else { "não foi possível abrir o terminal".into() })?;
    drop(pair.slave);
    let mut kill = child.clone_killer();
    let mut reader = pair.master.try_clone_reader().map_err(e)?;
    let mut writer = pair.master.take_writer().map_err(e)?;
    let out = sink.clone();
    std::thread::spawn(move || { let mut b = [0u8; 16384]; while let Ok(n) = reader.read(&mut b) { if n == 0 { break; } out(Event::Output(b[..n].to_vec())); } });
    std::thread::spawn(move || {
        let _done = done;
        let code = child.wait().map(|s| s.exit_code()).unwrap_or(1);
        std::thread::sleep(std::time::Duration::from_millis(150));
        sink(Event::State(State::Exit { message: format!("terminal encerrado (código {code})"), lost: false }));
    });
    // `master` precisa viver enquanto o terminal estiver aberto
    std::thread::spawn(move || {
        let master = pair.master;
        while let Some(i) = rx.blocking_recv() { match i {
            Input::Data(d) => { if writer.write_all(&d).and_then(|_| writer.flush()).is_err() { break; } }
            Input::Resize(c, r) => { let _ = master.resize(size(c, r)); }
            Input::Close => break,
            _ => {}
        } }
        let _ = kill.kill();
    });
    Ok(())
}
