# Sonda

Cliente SSH e Telnet para Windows com ping, tracert, mtr e teste de porta na mesma janela.

- `core/`: conexões, ferramentas de rede, banco e cofre (Rust)
- `src-tauri/`: janela e comandos (Tauri 2)
- `ui/`: interface (React, xterm.js)
- `instalador/`: script do instalador (NSIS)

## Compilar no Linux para Windows

    cd ui && npm ci && npm run build && cd ..
    cargo build --release -p sonda --features tauri/custom-protocol --target x86_64-pc-windows-gnu --target-dir target-win
    cd instalador && makensis sonda.nsi

## Testar

    cargo test -p sonda-core
    cd ui && npx vitest run

O teste de SSH só roda com `SONDA_SSHD=porta,usuário,senha,chave` apontando para um sshd local.
