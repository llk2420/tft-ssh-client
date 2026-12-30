# Guia de uso

## Hosts e pastas

A lista da esquerda guarda os equipamentos. Dê um duplo clique para conectar e arraste para organizar.

- **+ Host** cadastra um equipamento, e **+ Pasta** cria uma pasta. Pastas podem ter subpastas.
- A busca procura por nome, IP e pasta.
- Sem nome definido, o programa usa o nome que o equipamento mostra no prompt.
- Um host pode aparecer em outra pasta por meio de um atalho.
- Pelo botão direito dá para abrir em nova janela, pingar, traçar o caminho, abrir o MTR, testar a porta e ver o histórico.

Em **Mais**, a opção **Adicionar roteadores públicos** cria uma pasta com route servers abertos (RouteViews, AT&T e Hurricane Electric), para ver a internet a partir de outra rede.

## Logins salvos

Ficam em **Configurações > Credenciais**, e podem ser separados em grupos. O mesmo login pode servir a vários hosts. Apagar um login não apaga os hosts: eles voltam a pedir a senha.

## Comandos prontos

O botão **Comandos**, ou **Ctrl+Shift+K**, abre a biblioteca. Você busca pelo que quer fazer, e o programa mostra o comando do sistema do equipamento.

| Grupo | Exemplos |
|---|---|
| Localizar | Achar interface pela descrição, procurar texto na configuração |
| Alcance | Ping e traceroute a partir do equipamento, rota para um IP, dentro de VRF ou não |
| Porta e sinal | Resumo das interfaces, erros, sinal óptico, vizinhos LLDP |
| VLAN, MAC e ARP | Portas de uma VLAN, MACs aprendidos, tabela ARP, serviços L2 |
| Roteamento | Vizinhos BGP, OSPF e LDP, rotas recebidas e anunciadas |
| Logs e saúde | Logs, tempo ligado, CPU, memória, últimas mudanças |
| OLT e ONU | ONTs de uma PON, sinal óptico, busca por serial, ONTs esperando autorização |

Sistemas incluídos: Cisco IOS / IOS-XE, Cisco IOS-XR, Huawei VRP, Juniper Junos, Extreme EXOS, MikroTik RouterOS e OLT Huawei (MA56xx/MA58xx). Nem todo comando existe em todos eles.

## Backup da configuração

Entre no equipamento e deixe o terminal parado no prompt. Em equipamentos como o Cisco, entre antes no modo enable. Clique com o botão direito na aba e escolha **Backup da configuração**. O programa reconhece o sistema, pede a configuração completa e salva em `Documentos\TFT SSH Client\Backups`. Não digite na aba enquanto o backup roda.

O arquivo é texto comum e pode conter senhas do equipamento. Guarde com cuidado.

## Histórico

O histórico vem desligado e é ligado por host. Quando ligado, guarda o que aparece no terminal, com horário, criptografado e só neste computador. As sessões são apagadas depois de 30 dias. Conexões seriais não têm histórico.

## Ajuda na leitura do terminal

- IPs, interfaces, MACs e palavras como *up* e *down* ganham cor quando o equipamento não envia cor própria.
- Passe o mouse sobre um IP, MAC ou número de AS para ver o que é: privado, CGNAT, público, ou o fabricante do MAC.
- **Ctrl+clique** em um IP abre um ping a partir do seu computador.
- Ao colar várias linhas com o botão direito, o programa mostra o texto antes de enviar e retira caracteres invisíveis.

## Importar e exportar

Em **Mais > Importar**, o programa aceita:

- **CSV** com cabeçalho. Só a coluna `endereco` é obrigatória. As outras são `porta`, `protocolo`, `nome` e `pasta`. Um arquivo com coluna de senha é recusado.
- **MobaXterm** (`.mxtsessions`), com sessões SSH e Telnet.
- **TFT SSH Client** (`.tftssh`), e também os arquivos `.sonda` da versão 0.1.0.

Exemplo de CSV:

    endereco;porta;protocolo;nome;pasta
    10.0.0.1;22;ssh;Roteador da borda;Matriz/Roteadores
    10.0.0.2;23;telnet;Switch do andar 2;Matriz/Switches

Hosts já cadastrados não são alterados. A exportação de sessões leva hosts e pastas, sem usuários nem senhas. Os logins são exportados à parte, em **Configurações > Credenciais**, e esse arquivo leva as senhas. Os dois são criptografados com uma senha que você escolhe.

## Aparência

Em **Configurações > Aparência e terminal** há quatro temas de janela (Escuro, Petróleo, Grafite e Claro), temas do terminal e o tamanho da letra. O padrão é o Escuro, com detalhes em vermelho discreto.

## Atualização

Em **Configurações > Atualização**, clique em **Verificar atualização**. Se houver versão nova, o programa mostra as novidades e o botão **Baixar e instalar**. No fim ele fecha, atualiza e abre de novo. As abas abertas são encerradas. Hosts, senhas e histórico continuam salvos.

Na versão portátil, o zip novo é salvo na pasta Downloads, e você troca a pasta.

### Código de acesso, enquanto o repositório for privado

Com o repositório privado, o programa precisa de um código de acesso do GitHub para ler as versões. A tela pede o código na primeira vez:

1. Abra a página do GitHub pelo link da própria tela.
2. Em **Repository access**, escolha **Only select repositories** e marque `tft-ssh-client`.
3. Em **Permissions**, deixe só **Contents** como **Read-only**.
4. Clique em **Generate token**, copie o código e cole no programa.

O código fica no Cofre do Windows. Quando ele vencer, a tela pede outro. Se o repositório for público, nada disso é necessário.

## Atalhos

| Atalho | Ação |
|---|---|
| Ctrl+Shift+N | Terminal de rede |
| Ctrl+Shift+T | PowerShell |
| Ctrl+Shift+K | Comandos prontos |
| Ctrl+Shift+W | Fechar aba |
| Ctrl+Tab | Próxima aba |
| Ctrl+F | Buscar no terminal |
| Ctrl+Shift+C | Copiar |
| Ctrl+V | Colar |
| Ctrl+roda do mouse | Tamanho da letra só nesta aba |
| Ctrl+0 | Voltar ao tamanho normal |

O botão direito no terminal copia o texto selecionado. Sem seleção, ele cola.

O botão **Claude** abre o site claude.ai em outra janela, sem acesso às funções nem aos dados do programa.
