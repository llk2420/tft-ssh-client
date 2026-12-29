# Conexões

## SSH e Telnet

Escolha o protocolo na barra de cima, digite o endereço e clique em **Conectar**. A porta padrão é 22 no SSH e 23 no Telnet. Para outra porta, escreva `10.0.0.1:2222`. O host entra sozinho na lista da esquerda.

### Primeira conexão por SSH

O programa mostra a impressão digital da chave do servidor. Confira e clique em **Confiar e conectar**. Se essa chave mudar depois, a conexão é bloqueada e aparece um aviso. Só confirme que é outro equipamento se você souber que ele foi trocado ou reinstalado.

### Formas de login

- Usuário e senha, inclusive quando o equipamento faz perguntas na tela.
- Chave SSH, com ou sem senha. O programa guarda só o caminho do arquivo.
- Login salvo, que pode ser usado em vários equipamentos.

Um login salvo também pode ter a senha do enable e um comando para rodar logo depois de entrar.

### Equipamentos antigos

Alguns equipamentos só aceitam algoritmos fracos, como `diffie-hellman-group1-sha1` e `3des-cbc`. Eles ficam desligados. Quando for o caso, o programa oferece o botão **Conectar com algoritmos antigos** e guarda a escolha só naquele host.

### Telnet

O Telnet não é criptografado: usuário e senha passam legíveis pela rede. O login automático só acontece com um login que você liberou para Telnet.

## Porta serial

![Conectar por porta serial](imagens/porta-serial.png)

1. Ligue o cabo de console e clique em **Serial**.
2. Escolha a porta. Se ela não aparecer, clique em **Atualizar**. Se continuar sem aparecer, provavelmente falta o driver do cabo.
3. Escolha a velocidade. A maioria dos equipamentos usa 9600, e o MikroTik usa 115200.
4. Clique em **Conectar** e aperte **Enter** se a tela ficar vazia.

O programa lembra a última configuração de cada porta. Em **Opções avançadas** ficam:

| Opção | Valores | Padrão |
|---|---|---|
| Bits de dados | 5 a 8 | 8 |
| Paridade | nenhuma, par, ímpar | nenhuma |
| Bits de parada | 1 ou 2 | 1 |
| Controle de fluxo | nenhum, hardware, software | nenhum |
| Pausa por linha ao colar | 0 a 1000 ms | 50 ms |

A pausa evita que o console perca comandos quando você cola uma configuração grande. Aumente se notar linhas cortadas.

Clicando com o botão direito na aba serial você pode:

- fazer o **backup da configuração**;
- **digitar um login salvo**, sem escrever a senha à mão;
- **enviar o Break**, usado por exemplo para entrar no ROMMON de um Cisco e recuperar a senha.

| Mensagem | O que fazer |
|---|---|
| A porta está em uso ou bloqueada | Feche o outro programa que usa a porta, como o PuTTY |
| A porta não foi encontrada | Confira o cabo e o driver |
| A porta foi desconectada | O cabo saiu. Ligue de novo e clique em **Reconectar** |
| Aparecem letras embaralhadas | A velocidade está errada. Tente outra |

## Terminal local

O botão **+ Terminal** abre o PowerShell, o Prompt de comando ou o Linux (WSL) em uma aba. O WSL precisa estar instalado no Windows. **Ctrl+Shift+T** abre o PowerShell.
