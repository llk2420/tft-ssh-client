# Segurança

## Onde cada coisa fica

| O quê | Onde | Proteção |
|---|---|---|
| Senhas, senhas de chave e senha do enable | Gerenciador de Credenciais do Windows | Do próprio Windows, por usuário |
| Hosts, pastas, nomes de usuário e chaves de servidor conhecidas | `%LOCALAPPDATA%\br.sonda.app\sonda.db` | Sem criptografia, e sem senhas |
| Histórico das sessões | `%LOCALAPPDATA%\br.sonda.app\historico` | Criptografado. A chave fica no Gerenciador de Credenciais |
| Backups de configuração | `Documentos\TFT SSH Client\Backups` | Texto comum |
| Arquivos exportados | Pasta Downloads | Criptografados com a senha que você escolher |

Os arquivos exportados usam Argon2id para derivar a chave e XChaCha20-Poly1305 para criptografar. A senha precisa de pelo menos 12 caracteres. Sem ela não há como recuperar o conteúdo.

## Cuidados do programa

- A chave de cada servidor SSH é guardada na primeira conexão. Se mudar, a conexão é bloqueada.
- Algoritmos fracos ficam desligados e só são aceitos no host em que você permitir.
- O login automático por Telnet depende de uma liberação em cada login salvo.
- Senhas salvas digitadas pelo menu vão direto para a conexão, sem passar pela tela do programa.
- O programa não tem telemetria nem servidor próprio. Os testes de rede e as conexões saem direto do seu computador.

## Atualização

- O programa só consulta o GitHub quando você clica em **Verificar atualização**, ou em **Baixar e instalar**.
- O download usa HTTPS, e o arquivo só é instalado se o tamanho e o SHA-256 forem os publicados no repositório.
- Essa conferência protege contra arquivo corrompido ou trocado no caminho. Ela não protege se alguém conseguir gravar no repositório, então use verificação em duas etapas na sua conta do GitHub.
- O código de acesso fica no Cofre do Windows e só é enviado ao GitHub. Crie com permissão apenas de leitura e só para este repositório.

## O que depende de você

- Backups de configuração costumam conter senhas e comunidades SNMP. Não envie esses arquivos para este repositório.
- Se uma senha aparecer na tela com o histórico ligado, ela também fica no histórico.
- Desinstalar o programa não apaga os dados. Para apagar tudo, remova a pasta `%LOCALAPPDATA%\br.sonda.app` e as entradas `Sonda` no Gerenciador de Credenciais.
