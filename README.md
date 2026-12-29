# Twenty-four Twenty SSH Client

Nome curto: TFT SSH Client.

Cliente SSH, Telnet e serial (COM) para Windows com ping, tracert, mtr e teste de porta na mesma janela.

- `core/`: conexões, ferramentas de rede, banco e cofre (Rust)
- `src-tauri/`: janela e comandos (Tauri 2)
- `ui/`: interface (React, xterm.js)
- `instalador/`: script do instalador (NSIS)

## Compilar no Linux para Windows

    cd ui && npm ci && npm run build && cd ..
    cargo build --release -p sonda --features tauri/custom-protocol --target x86_64-pc-windows-gnu --target-dir target-win
    cd instalador && makensis tft-ssh-client.nsi

## Nomes internos

O programa se chamava Sonda até a 0.1.0. Estes nomes não mudaram, para manter os dados já salvos: identificador e pasta `br.sonda.app`, `sonda.db`, serviço `Sonda` no Cofre do Windows, início dos arquivos exportados, e os pacotes `sonda` e `sonda-core`. A importação aceita também os arquivos antigos `.sonda` e `.sondacred`.

## Testar

    cargo test -p sonda-core
    cd ui && npx vitest run

O teste de SSH só roda com `SONDA_SSHD=porta,usuário,senha,chave` apontando para um sshd local.
