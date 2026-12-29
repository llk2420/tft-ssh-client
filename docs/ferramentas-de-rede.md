# Ferramentas de rede

Clique em **+ Rede**, ou aperte **Ctrl+Shift+N**, para abrir o terminal de rede. Os testes saem do seu computador, e não do equipamento em que você está conectado.

Os botões **Ping**, **Tracert**, **MTR** e **Porta** usam o endereço digitado na barra de cima. Com a barra vazia, usam o endereço da aba SSH ou Telnet que estiver aberta. As mesmas ferramentas aparecem ao clicar com o botão direito em um host.

![Terminal de rede](imagens/terminal-de-rede.png)

## Resumo

| Comando | Outros nomes aceitos |
|---|---|
| `ping <host>` | |
| `tracert <host>` | `traceroute`, `trace` |
| `mtr <host>` | `winmtr`, `pathping` |
| `porta <host> <portas>` | `port`, `tcp`, `tcping`, `telnet`, `nc` |
| `dns <nome ou IP>` | `nslookup` |
| `ip` | `ipconfig` |
| `ajuda` | `help`, `?` |
| `limpar` | `cls`, `clear` |
| `sair` | `exit`, `quit` |

**Ctrl+C** ou **q** para o comando em andamento. As setas para cima e para baixo repetem os comandos anteriores, e **Tab** completa o nome do comando. Em qualquer teste, `-4` força IPv4 e `-6` força IPv6. Sem essas opções, um nome que tem os dois usa IPv4.

As cores do tempo ajudam a leitura: verde até 50 ms, amarelo até 150 ms e vermelho acima disso.

## Ping

    ping 8.8.8.8
    ping 10.0.0.1 -t
    ping 10.0.0.1 -n 20 -l 1400

| Opção | O que faz | Padrão |
|---|---|---|
| `-t` | Repete até você parar | desligado |
| `-n` | Quantidade de pacotes | 4 |
| `-l` | Tamanho dos dados, em bytes | 32 |
| `-w` | Tempo de espera, em ms | 4000 |
| `-i` | TTL do pacote | 128 |

No fim aparecem os pacotes enviados, recebidos e perdidos, e os tempos mínimo, máximo e médio.

- **Sem resposta:** nada voltou dentro do prazo. O host pode estar desligado ou bloquear ping.
- **Host inacessível:** alguém no caminho avisou que não consegue entregar o pacote.
- **TTL expirou:** o pacote passou por roteadores demais. Pode ser um laço de roteamento.

## Tracert

    tracert 8.8.8.8
    tracert -d 8.8.8.8

| Opção | O que faz | Padrão |
|---|---|---|
| `-d` | Não procura o nome de cada salto, e termina mais rápido | desligado |
| `-h` | Máximo de saltos | 30 |
| `-w` | Tempo de espera, em ms | 2000 |

Cada salto recebe três testes. Um asterisco significa que aquele teste não teve resposta. Um salto sem resposta no meio do caminho é comum, porque muitos roteadores não respondem a esse tipo de teste.

## MTR

O MTR junta o ping e o tracert: testa todos os saltos uma vez por segundo e atualiza a tabela na tela.

    mtr 8.8.8.8
    mtr -d -c 100 8.8.8.8

![MTR](imagens/mtr.png)

| Opção | O que faz | Padrão |
|---|---|---|
| `-d` | Não procura nomes | desligado |
| `-c` | Quantidade de rodadas | até você parar |
| `-h` | Máximo de saltos | 30 |
| `-w` | Tempo de espera, em ms | 1000 |

| Coluna | Significado |
|---|---|
| Perda | Porcentagem de testes sem resposta naquele salto |
| Env | Testes enviados |
| Último, Média, Melhor, Pior | Tempos em ms |
| Desv | Variação do tempo. Valor alto indica latência instável |

**Como ler a perda.** Perda em um só salto do meio costuma ser o roteador limitando as próprias respostas. Perda que começa em um salto e continua até o destino indica problema de verdade a partir dali.

Ao parar, a última tabela fica no terminal, pronta para copiar e enviar em um chamado.

## Teste de porta

Testa portas TCP em IP público ou de LAN.

    porta 10.0.0.1 22
    porta 10.0.0.1 22,80,443,8000-8010
    porta 200.0.0.1:3389
    porta 10.0.0.1 22 -t

| Opção | O que faz | Padrão |
|---|---|---|
| `-t` | Repete sem parar, com uma porta só | desligado |
| `-w` | Tempo de espera, em ms | 3000 |

| Resultado | Significado |
|---|---|
| **aberta** | A conexão foi aceita |
| **fechada** | O host respondeu recusando. Ele está ligado, mas nada escuta nessa porta |
| **sem resposta** | Firewall, NAT ou host desligado |
| **inacessível** | Não há rota até o host |

O limite é de 1024 portas por vez. Acima de 32 portas, a lista mostra só as abertas, e o resumo conta todas. O teste é apenas TCP. Portas UDP não são testadas.

Teste somente redes suas ou em que você tem autorização.

## DNS

    dns exemplo.com
    dns 8.8.8.8

Com um nome, mostra os endereços. Com um IP, mostra o nome do DNS reverso, se existir. A consulta usa o DNS configurado no Windows.

## IP

    ip

Lista os endereços e as placas de rede deste computador.
