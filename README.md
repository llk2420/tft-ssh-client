# Twenty-four Twenty SSH Client

**TFT SSH Client**, na forma curta. É um programa para Windows que junta, na mesma janela, o acesso a equipamentos de rede (SSH, Telnet e porta serial) e as ferramentas de diagnóstico do dia a dia: ping, tracert, MTR, teste de porta e DNS. Não é preciso abrir o cmd.

![Tela inicial](docs/imagens/tela-inicial.png)

## Ferramentas integradas

| Ferramenta | Para que serve | Como abrir |
|---|---|---|
| **Ping** | Ver se um host responde, com tempo e perda | Botão Ping, ou `ping 8.8.8.8 -t` |
| **Tracert** | Ver o caminho até o destino, salto por salto | Botão Tracert, ou `tracert 8.8.8.8` |
| **MTR** | Acompanhar perda e latência de cada salto ao vivo | Botão MTR, ou `mtr 8.8.8.8` |
| **Porta** | Testar portas TCP em IP público ou de LAN | Botão Porta, ou `porta 10.0.0.1 22,80,443` |
| **DNS** | Resolver um nome, ou achar o nome de um IP | `dns exemplo.com` |
| **IP** | Listar os endereços deste computador | `ip` |
| **SSH e Telnet** | Acessar roteadores, switches, OLTs e servidores | Barra de cima, ou duplo clique em um host |
| **Serial (COM)** | Acessar o console pelo cabo, com backup e Break | Botão Serial |
| **Terminal local** | PowerShell, Prompt de comando e WSL em abas | Botão + Terminal |
| **Comandos prontos** | Biblioteca com 34 consultas, para 7 sistemas de equipamento | Botão Comandos |
| **Atualização** | Baixar e instalar a versão nova do programa | Configurações, aba Atualização |
| **Backup** | Salvar a configuração do equipamento em arquivo | Botão direito na aba |

O ping, o tracert e o MTR são do próprio programa: não chamam o `ping.exe` nem pedem administrador.

![Ping, tracert e teste de porta na mesma aba](docs/imagens/terminal-de-rede.png)

## Instalar

1. Baixe o [TFT-SSH-Client-Instalador.exe](downloads/TFT-SSH-Client-Instalador.exe), versão 0.4.0. Na página que abrir, clique no botão de download.
2. Abra o arquivo. A instalação é só para o seu usuário e não pede administrador.
3. O programa ainda não tem assinatura digital, então o Windows pode avisar que o editor é desconhecido. Clique em **Mais informações** e em **Executar assim mesmo**.

Também existe a [versão portátil, em zip](downloads/TFT-SSH-Client-portatil.zip). Extraia a pasta inteira, porque o `WebView2Loader.dll` precisa ficar ao lado do programa. As duas versões usam o WebView2 da Microsoft, que normalmente já vem no Windows 10 e 11.

Para atualizar, abra **Configurações > Atualização** e clique em **Verificar atualização** (a partir da versão 0.4.0). Também dá para fechar o programa e rodar o instalador novo. Hosts, senhas e histórico continuam salvos. Veja os detalhes no [guia de uso](docs/guia-de-uso.md#atualização).

## Documentação

- [Ferramentas de rede](docs/ferramentas-de-rede.md): todos os comandos, opções e como ler os resultados
- [Conexões](docs/conexoes.md): SSH, Telnet, porta serial e terminal local
- [Guia de uso](docs/guia-de-uso.md): hosts, logins, comandos prontos, backup, histórico, importação e atalhos
- [Segurança](docs/seguranca.md): onde ficam as senhas e o que é criptografado
- [Desenvolvimento](docs/desenvolvimento.md): organização do código, compilação e testes
- [Mudanças](CHANGELOG.md): o que entrou em cada versão

## O que ainda não faz

- Transferência de arquivos (SFTP), túneis e agente de chaves SSH.
- Atualização sem clique: o programa só procura versão nova quando você pede.
- Histórico e lista de hosts para conexões seriais.

## O que já foi testado

O SSH foi testado contra um servidor OpenSSH. O Telnet e a serial foram testados contra um console Cisco simulado. As ferramentas de rede e a serial também rodaram no Wine, um simulador de Windows. Ainda falta confirmar no uso real: a janela em um Windows de verdade, o terminal local, um cabo serial físico, equipamentos de cada fabricante e IPv6.

## Autor

Criado por **Lucas Hefler Barreto**, com ajuda do Claude no desenvolvimento.

## Licença

O código deste repositório ainda não tem uma licença definida. As bibliotecas usadas e as licenças delas estão em [LICENCAS.txt](LICENCAS.txt). A lista de fabricantes por MAC tem licença própria, em [ui/src/oui.LICENSE.txt](ui/src/oui.LICENSE.txt).
