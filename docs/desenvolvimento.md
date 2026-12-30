# Desenvolvimento

O programa usa Rust e [Tauri 2](https://tauri.app) na parte nativa, e React com [xterm.js](https://xtermjs.org) na interface.

## Organização

| Pasta | Conteúdo |
|---|---|
| `core/` | Conexões, ferramentas de rede, banco e criptografia. Não depende da interface |
| `core/src/net/` | Terminal de rede: `icmp.rs` envia os pacotes, `tools.rs` tem os comandos, `mod.rs` tem a linha de comando |
| `core/src/ssh.rs`, `telnet.rs`, `serial.rs`, `local.rs` | Um arquivo por tipo de conexão |
| `core/src/session.rs` | Tipos comuns: o que entra e o que sai de uma sessão |
| `core/src/update.rs` | Consulta a versão nova no GitHub, baixa e confere |
| `core/src/watch.rs` | Lê o prompt: nome do equipamento, login do Telnet e enable |
| `src-tauri/` | Janela e comandos chamados pela interface |
| `ui/` | Interface |
| `ui/src/library.ts` | Comandos prontos e comandos de backup de cada fabricante |
| `instalador/` | Script do instalador (NSIS) |

Cada sessão recebe `Input` (teclas, tamanho da janela, respostas) e devolve `Event` (texto do terminal ou mudança de estado). Para criar um tipo novo de conexão, siga esse formato e acrescente a opção em `Open`, no `src-tauri/src/main.rs`.

No Windows, o ping usa a API `IcmpSendEcho`, que não pede administrador. Na serial, uma única thread lê e escreve, porque no Windows as duas operações na mesma porta esperam uma pela outra.

## Compilar no Linux para Windows

É preciso ter Rust com o alvo `x86_64-pc-windows-gnu`, mingw-w64, Node.js e NSIS.

    cd ui && npm ci && npm run build && cd ..
    cargo build --release -p sonda --features tauri/custom-protocol --target x86_64-pc-windows-gnu --target-dir target-win
    cd instalador && makensis tft-ssh-client.nsi

O instalador sai em `instalador/TFT-SSH-Client-Instalador.exe`. Para publicar, descreva a versão no `CHANGELOG.md` e rode `python3 instalador/publicar.py`, que prepara a pasta `downloads/`. O botão de atualização lê o arquivo `downloads/versao.json` da branch `main`, então a versão nova aparece para o usuário assim que essa pasta é enviada.

A pasta `downloads/` guarda o instalador e o zip da versão mais recente, com os códigos SHA-256 para conferência. O número da versão fica em cinco arquivos: `core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `ui/package.json` e `instalador/tft-ssh-client.nsi`.

## Testar

    cargo test -p sonda-core
    cd ui && npx vitest run

Os testes de SSH contra um servidor só rodam com `SONDA_SSHD=porta,usuário,senha,chave`, apontando para um sshd local. Sem essa variável, eles passam sem testar nada. O teste de ping precisa de permissão para ICMP no Linux.

Dois exemplos ajudam a testar sem abrir a janela:

    cargo run -p sonda-core --example rede -- ping 8.8.8.8
    cargo run -p sonda-core --example serial -- COM3 9600 "show version"

A variável `SONDA_DADOS` aponta para outra pasta de dados, para não mexer nos dados reais durante os testes.

## Nomes internos

O programa se chamava Sonda até a 0.1.0. Alguns nomes antigos foram mantidos para não perder os dados de quem já usa:

- o identificador e a pasta `br.sonda.app`, e o banco `sonda.db`;
- o serviço `Sonda` no Gerenciador de Credenciais;
- o começo dos arquivos exportados;
- os pacotes `sonda` e `sonda-core`.
