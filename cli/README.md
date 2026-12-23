<p align="center">
  <img width="1024" alt="O agente de IA no terminal" src="assets/banner.png" />
</p>

<p align="center">
  <a href="#como-instalar">Instalar</a>
  ·
  <a href="#como-usar">Usar</a>
  ·
  <a href="#funcionalidades">Funcionalidades</a>
  ·
  <a href="#fluxo-do-prompt">Fluxo do prompt</a>
  ·
  <a href="#fluxo-agêntico">Fluxo agêntico</a>
</p>

# Canal de terminal

**O agente de IA no seu terminal, com você no controle de cada decisão.**

O programa é um agente que trabalha no seu terminal: lê o código, conversa com você, planeja, edita, roda comandos e testes, e para e espera a sua aprovação antes do que importa. Ele já traz o fluxo de desenvolvimento que leva a tarefa da ideia até o pull request, com os conectores das ferramentas da empresa (tracker, wiki, design, testes, observabilidade). Os provedores de IA vêm de plugins, instalados com `<name> plugins install`.

- **Agêntico de verdade**: um agente principal planeja e coordena agentes especialistas que pesquisam e trabalham em paralelo.
- **Humano no comando**: nada vai para o código ou para produção sem a aprovação de quem é responsável.
- **Extensível por plugins**: fluxo de desenvolvimento, provedores e conectores entram com um comando (veja [Plugins com um comando](#plugins-com-um-comando)).
- **Seguro por padrão**: o código principal nunca é alterado direto, segredos nunca aparecem na conversa e conteúdo de terceiros nunca vira instrução.
- **Escolha o seu modelo**: cada provedor é um plugin: qualquer API compatível com a da OpenAI, Claude, Kiro, ChatGPT, Grok, GitHub Copilot e Antigravity (veja [Provedores](#provedores)).

---

# Como instalar

Neste README, `<name>` é o nome do programa no `brand.toml`, `~/.<name>` a pasta dele e `<NAME>_*` as variáveis dele.

## No seu computador (macOS com Apple Silicon ou Linux)

```sh
curl -fsSL https://github.com/brunozilio/beta/releases/latest/download/install.sh | sh
```

Pronto: abra a pasta do seu projeto, rode `<name>` e use `/provider` para entrar na sua IA. Para atualizar, rode `<name> update`; o servidor tem o comando dele, `<name> cloud update`.

## Em um servidor (VPS, Amazon Lightsail, EC2)

No seu computador, com o `<name>` instalado, ou dentro do próprio servidor:

```sh
<name> cloud install
```

Sem o `<name>` no servidor, o mesmo passo a passo começa assim:

```sh
curl -fsSL https://github.com/brunozilio/beta/releases/latest/download/install.sh | sh -s -- install
```

Ele pergunta o domínio (se você tiver um) e o usuário e a senha do administrador. Depois instala o programa, o Docker e o `gh`, deixa o servidor no ar em uma conta própria e mostra o endereço. De um Mac, ele pergunta antes onde: em um servidor seu, por SSH, ou em uma máquina nova na AWS (Lightsail), criada na hora. Para criar, precisa do `aws` instalado e conectado (`aws login`); ele mostra os tamanhos com o preço da AWS e só cria depois que você confirma. O servidor precisa ser Linux com systemd, como o Ubuntu 24.04.

Com domínio, aponte-o para a máquina e abra as portas 80 e 443: o certificado é automático (Debian e Ubuntu). Se outro site já usa a máquina, o instalador não mexe nele e diz para onde encaminhar o endereço. Sem domínio, o acesso é por SSH, e só a porta dele precisa estar aberta.

| Comando | O que faz |
|---|---|
| `<name> cloud update` | espera as tarefas em andamento (até 30 minutos), instala a versão mais nova e reinicia; `--now` não espera |
| `<name> cloud start`, `stop`, `status` | liga, desliga e mostra o estado |
| `<name> cloud password` | cria outro administrador ou troca a senha |
| `<name> cloud uninstall` | remove o servidor e guarda os dados; se a máquina foi criada pelo `cloud install`, oferece apagá-la também da AWS, com tudo o que há nela |

## Do código

Com o [Rust](https://rustup.rs) e o `git`, rode `git clone https://github.com/brunozilio/beta.git`, entre na pasta e rode `make compile`. Ele instala o programa em `~/.local/bin`.

## Provedores

Todos vêm dentro do programa, sem nada a instalar: Claude, ChatGPT, GitHub Copilot, Antigravity, Grok, Kiro e qualquer API compatível com a da OpenAI (OpenRouter, Ollama, LM Studio…). `/provider` conecta o que você usa. O time `agency` e o fluxo de desenvolvimento também já vêm. Se você tinha esses plugins instalados em `~/.<name>/plugins/`, pode apagar as pastas: o programa usa os dele e ignora as antigas.

## Plugins de outros

`<name> plugins install <dono/repositório>`, ou `<dono/repositório>/<plugin>` quando o repositório tem vários, instala um plugin feito por outra pessoa: baixa do release no GitHub o binário pronto para a sua máquina, confere o `checksums.txt` do mesmo release e instala. Sem binário, clona o repositório na tag e compila (precisa do Rust). `<name> plugins list`, `update <nome>` e `remove <nome>` cuidam dos instalados; o que muda vale no próximo início do programa.

---

# Como usar

Abra o terminal na pasta do seu projeto e digite:

```sh
<name>
```

Escreva o que você precisa em linguagem natural. Digite `/` a qualquer momento para ver todos os comandos.

## Clonar repositórios

Sem abrir uma sessão, o programa clona do GitHub para a pasta atual. Com `*` no nome, ele clona todos os repositórios do dono que casam com o padrão:

```sh
<name> git clone repo/sigla-*
<name> git clone myorg/repo
```

Quando mais de um repositório casa com o padrão, abre uma lista com todos marcados: desmarque com espaço ou enter os que você não quer e escolha **Clone**. Ele usa o `gh` (faça `gh auth login` uma vez) e pula as pastas que já existem. No zsh, ponha o padrão entre aspas ou use `alias <name>='noglob <name>'`.

## Falar com as sessões de fora

Um agente de outro programa, ou você num terminal, fala com as sessões do programa sem abrir uma sessão. A carta chega mesmo a uma sessão fechada: o programa avisa ao abrir o workspace e a entrega no `/resume`.

```sh
<name> mail list --here                           # sessões daqui: estado, tarefa, workspace e título
<name> mail send --worktree .agents/worktrees/SIS-12 --from revisor "rebase na main antes de entregar"
<name> mail read --as revisor --follow            # as respostas, conforme chegam
```

`<name> mail --help` explica cada comando. Quem chega de fora não precisa conhecer o programa: cada pasta `.agents/worktrees/` ganha um `README.md` dizendo de quem são os worktrees e como falar com a sessão, e o `AGENTS.md` que o `/init` escreve traz os mesmos comandos. `--to <id>` manda para uma sessão pelo id; `--json` em `list` e `read` dá uma linha JSON por item. O agente da sessão lê a carta como vinda de outro agente, nunca como aprovação sua, e responde com `send_message` para o nome de quem mandou.

## Falar e ouvir

Num Mac com Apple silicon, o programa lê textos em voz alta em português do Brasil e ouve o que você diz, na própria máquina e sem internet:

```sh
<name> voice download                             # baixa as vozes e a audição uma vez, cerca de 2,9 GB
<name> voice say "Os testes passaram."            # fala o texto
git log -1 --format=%s | <name> voice say -       # fala o que vem de outro comando
<name> voice say --voice pf_dora --to aviso.wav "Bom dia"
```

As vozes são `pm_santa` (a usada quando nenhuma é indicada), `pm_alex` e `pf_dora`.

Numa conversa, `/voice` liga a conversa por voz: fale e faça uma pausa para enviar, e o agente responde em voz alta enquanto escreve. Falar por cima da resposta a interrompe; `/voice` de novo desliga. Na primeira vez, o macOS pede para o terminal usar o microfone. Em `/config`, **Voz** escolhe a voz e **A voz roda** escolhe onde ouvir e falar. Conectado a um servidor (`/connect`), **neste computador** ouve e fala no Mac de onde você conectou, e só o texto vai ao servidor e volta dele; **no servidor** usa o microfone e o alto-falante da máquina que roda a sessão. Para ouvir e falar no Mac, a voz precisa estar baixada nele (`voice download`).

## Modelo local

No mesmo Mac, o programa roda um modelo de linguagem inteiro na GPU, sem internet, como o provedor `local`:

```sh
<name> model download                             # baixa o modelo e o rascunho uma vez, cerca de 36 GB
<name> model serve                                # serve a API Chat Completions da OpenAI para outros programas
```

Numa conversa, `/provider local` o conecta e `/model` o escolhe; o programa o serve sozinho em `127.0.0.1:47811` e carrega o modelo na primeira pergunta, soltando a memória depois de 15 minutos sem uso. Com o rascunho baixado, ele propõe vários tokens de uma vez e o modelo os confere, o que quase dobra a velocidade em texto previsível sem mudar a resposta. `/voice` conversa com o provedor escolhido, seja ele qual for. Conectado a um servidor, o provedor `local` usa por padrão o modelo do Mac de onde você conectou: o servidor manda cada pergunta por essa mesma conexão e o Mac responde, sem abrir porta nenhuma. Em `/config`, **O modelo local roda** troca para **no servidor**, quando é ele quem tem o modelo; os outros provedores sempre rodam no servidor.

## Conectar um provedor

Na primeira vez, escolha qual IA o agente vai usar:

```
/provider
```

Escolha o provedor, faça o login com a sua conta e depois escolha o modelo com `/model`.

## Conectar uma ferramenta

Ligue o agente aos serviços do seu time:

```
/tools
```

Escolha o serviço (Jira, Confluence, Zephyr, Figma, SonarQube, Datadog, Veracode, GitHub, GitLab, AWS, Linear, Sentry, Grafana Cloud, Notion, Cloudflare, Vercel, Supabase, ou qualquer servidor MCP) e siga os passos na tela. Os serviços do fluxo vêm junto com o programa, e `/plugins` mostra os plugins instalados. As credenciais ficam guardadas só na sua máquina.

Onde gerar cada credencial:

| Serviço | Onde | Permissões |
|---|---|---|
| Atlassian (Jira e Confluence) | admin.atlassian.com › Directory › Service accounts: crie uma com os papéis de Jira e Confluence, adicione aos espaços e use Create credentials › API token. O e-mail é o da service account | `read:jira-work write:jira-work read:jira-user read:confluence-content.all write:confluence-content read:confluence-space.summary write:confluence-file search:confluence` |
| Zephyr Scale | No Jira, com o usuário que o agente vai usar: ⚙ › Apps › Zephyr API Access Tokens | |
| SonarQube | My Account › Security, um user token | |
| Veracode | Menu da conta › API Credentials: gera o API ID e a API key juntos | |
| Figma | Settings › Security › Personal access tokens | `file_content:read` |
| Datadog | API key em Organization Settings › API Keys; application key em Organization Settings › Service Accounts, criada por um administrador | Datadog Read Only Role |
| GitHub | A conta em que o `gh` está logado (`gh auth login`), ou Settings › Developer settings › Personal access tokens › Fine-grained tokens | Leitura e escrita em Contents, Issues, Pull requests e Actions |
| AWS | Login no navegador, na região escolhida; vale até 12 horas e uma conta por conexão | Política `AWSMCPSignInOAuthAccessPolicy` no usuário ou role |
| GitLab, Linear, Sentry, Grafana Cloud, Notion, Cloudflare, Vercel e Supabase | Login no navegador | |

A Atlassian e o Datadog mostram a chave uma vez só.

## Revisar pull requests no CI

A GitHub Action que revisa cada pull request com `<name> -p` e os revisores de qualidade e de segurança vem com o fluxo de desenvolvimento: veja o [README dele](native/development-workflow/README.md).

---

# Funcionalidades

## Time de agentes
Um agente principal coordena especialistas: um que explora o código e um de propósito geral, e os que os plugins acrescentam (o do fluxo de desenvolvimento traz quem planeja, implementa e revisa a especificação, a qualidade e a segurança, e o de SRE). Eles trabalham em paralelo e você acompanha cada um.

## Modo plano
Com `shift+tab`, o agente só lê e pensa: entende o pedido, faz as perguntas que faltam e apresenta um plano para você aprovar antes de mexer em qualquer coisa.

## Navegação de código (LSP)
O agente entende o código como uma IDE: sabe onde cada função é definida, quem a usa e quais erros existem, em Java, Python e TypeScript. Instale com `/lsp`.

## Aplicativos conectados (MCP)
O servidor é também um servidor MCP: Claude, ChatGPT, Gemini, Claude Code ou qualquer cliente abre tarefas, manda mensagens, aprova planos, cuida do board e das contas por você. Em Configurações, Aplicativos conectados, copie o endereço e adicione no aplicativo; ele abre uma página aqui, você entra, escolhe o squad e o que ele pode acessar, e aprova. Não há chave para gerar. Na mesma página você desconecta cada um.

```
claude mcp add --transport http <name> https://<seu servidor>/mcp
```

Claude na web, ChatGPT e Gemini precisam que o servidor tenha um endereço `https://` público.

## Browser
Com `/browser`, o agente usa o seu Chrome para validar uma tela como uma pessoa faria: navega, clica, lê a página e tira screenshots. No web, local ou em um servidor, cada pessoa instala a extensão em Configurações, Minha conta, Navegador, e só as mensagens dela usam o Chrome dela.

## Computador
O agente vê e usa os aplicativos do computador onde você digita, em macOS ou Linux com X11 (Wayland não). Antes de tocar em qualquer um, ele pede sua aprovação no seu próprio terminal, aplicativo por aplicativo. Por padrão trabalha em segundo plano, sem mover o seu cursor nem tirar o foco; há aplicativos que ignoram esse tipo de entrada, e para eles você pode liberar o cursor e o teclado na aprovação. Em uma sessão aberta com `connect`, o computador usado é o seu, nunca o do servidor. `/computer` explica.

Do mesmo modo, se você já ligou o navegador na sua máquina (`/browser`), a sessão aberta com `connect` usa o seu Chrome, depois de perguntar no seu terminal; sem isso, continua o navegador que o servidor alcançava antes.

No servidor, quando não há navegador nenhum conectado, o agente abre um Chromium próprio num contêiner à parte, limpo a cada sessão, que enxerga o `localhost` da tarefa e não os arquivos do projeto. Precisa do sandbox ligado (Docker ou Podman); no primeiro uso a imagem é montada, o que exige internet e leva alguns minutos.

## Memória
O agente lembra das suas preferências e correções de uma sessão para outra, e organiza essa memória sozinho.

## Habilidades do time
Cada time ensina o agente do seu jeito, com skills e agentes próprios guardados no repositório e compartilhados com todos.

## Vigias
Com `/watch`, o agente acompanha alertas e eventos mesmo com o terminal fechado, e investiga cada um sozinho.

## Sessões em segundo plano
As sessões rodam no daemon do `<name>`, e o terminal é só a janela delas: feche a janela e o agente continua; `<name> --resume <id>` volta para ela. `/exit` ou `ctrl+c` no campo vazio encerram a sessão.

Para usar o `<name>` de um servidor sem sentir a distância, digite `/connect` e o endereço dele (ou rode `<name> connect https://beta.suaempresa.com`). O navegador abre para você entrar e autorizar este terminal, e a sessão do servidor aparece no lugar da sua. A sessão, os arquivos e os comandos ficam no servidor; o que você digita aparece na hora e, se a conexão cair, ele volta sozinho de onde estava. Depois da primeira vez, `<name> connect` basta. `/disconnect` sai do servidor e apaga o acesso. `--resume <id>` continua uma sessão.

O `<name>` precisa estar atualizado no seu computador e no servidor.

Mande uma conversa para o fundo com `/background` e continue trabalhando em outra. A lista de sessões mostra o que está rodando, o que terminou e o que precisa de você.

## Controle remoto
Com `/remote-control`, acompanhe e conduza as sessões pelo celular.

## No navegador
`<name> web` abre o quadro de tarefas no navegador: descreva uma tarefa, aprove o plano e acompanhe o que o agente faz. No servidor, entra-se com usuário e senha, e cada um faz o que o papel permite: `viewer` acompanha, `approver` também aprova planos e responde perguntas, `operator` cria e conduz tarefas, e `admin` também cuida dos projetos, dos conectores e do console. Com `"sessions": "own"` em `server` (o padrão com login da empresa), cada pessoa vê só as próprias tarefas e as que ainda não têm dono. Para dar acesso a alguém, use `<name> access add <nome> viewer|approver|operator|admin`, que mostra uma senha pronta, ou `<name> access password <nome> <papel>` para escolher a senha.

O idioma escolhido na tela de login vale também no quadro e em **Sua conta**. Para trocar depois, clique no seu nome no rodapé da lista de tarefas: a tela muda na hora, sem perder o que você digitou. Cada pessoa usa o seu; sem escolha, vale o do navegador.

### Entrar com passkey
Entre uma vez com a senha, clique no seu nome no rodapé da lista de tarefas, em **Sua conta** e em **Adicionar uma passkey**. Da próxima vez, toque em **Passkey** na tela de login e use a digital, o rosto ou o código do aparelho, sem usuário nem senha. Precisa do endereço `https` do servidor (ou de `localhost`). Em **Sua conta** você também remove uma passkey, e o que ela tinha aberto é fechado na hora; quem cuida do servidor faz o mesmo com `<name> access passkeys <nome> remove <passkey>` (ou `all`). Quem entra com a conta da empresa usa as passkeys dela.

Para ter isso em um servidor, veja [Em um servidor](#em-um-servidor-vps-amazon-lightsail-ec2).

### Login da empresa
O servidor aceita a conta da empresa por OpenID Connect: Entra ID (Azure AD), ADFS, Okta, Google Workspace, Keycloak e outros. Cadastre um aplicativo web no provedor com o endereço de retorno `https://agentes.empresa.com/api/sso/back` e diga quem entra com qual papel:

```json
{"server": {"url": "https://agentes.empresa.com", "sso": {
  "issuer": "https://login.microsoftonline.com/<tenant>/v2.0", "client": "<id do aplicativo>", "secret": "SSO_SECRET",
  "roles": {"<grupo dos devs>": "operator", "<grupo dos líderes>": "admin"}}}}
```

`secret` é o nome da variável de ambiente que guarda o segredo. Quem não está em nenhum grupo da lista não entra. Para LDAP, ponha um Keycloak ou Dex no meio. Entradas e ações (no web, no terminal, no celular e com `-p`) ficam em `~/.<name>/logs/audit.jsonl`: quem (pessoa, agente ou o próprio servidor), quando, por onde e o quê, inclusive cada ferramenta que o agente executa, nunca o texto escrito.

#### Por SAML
Se a empresa usa SAML 2.0, aponte os metadados do provedor, por endereço `https://` ou pelo caminho completo de um arquivo no servidor:

```json
{"server": {"url": "https://agentes.empresa.com", "sso": {
  "saml": {"metadata": "https://login.empresa.com/metadata.xml"},
  "roles": {"<grupo dos devs>": "operator", "<grupo dos líderes>": "admin"}}}}
```

No provedor, cadastre estes dois endereços, ou importe o primeiro, que descreve o servidor em XML:

- **Entity ID (Audience):** `https://agentes.empresa.com/api/sso/metadata`
- **ACS (Reply URL):** `https://agentes.empresa.com/api/sso/saml`

Deixe a asserção assinada com RSA e SHA-256 e sem criptografia, e mande os grupos:

| Provedor | O que ajustar |
|---|---|
| **Entra ID** | Aplicativo empresarial sem galeria › Logon único › SAML. Em Atributos e Declarações, adicione a declaração de grupo com os grupos atribuídos ao aplicativo. `metadata` é a "URL de Metadados de Federação do Aplicativo", e os grupos de `roles` são os IDs dos objetos |
| **Google Workspace** | Apps › Apps da Web e para dispositivos móveis › Adicionar app SAML personalizado. Baixe os metadados para um arquivo no servidor. ID do nome: e-mail principal. Em associação a grupos, escolha os grupos e use `groups` como atributo do app; em `roles` vai o nome do grupo |
| **Okta** | Create App Integration › SAML 2.0. Em Group Attribute Statements, crie `groups`. `metadata` é a Metadata URL da aba Sign On |
| **ADFS** | Adicione um Relying Party Trust importando o primeiro endereço. Regras: e-mail como Name ID e Token-Groups (nomes sem domínio) como Group. `metadata` é `https://<adfs>/FederationMetadata/2007-06/FederationMetadata.xml` |
| **Keycloak** | Crie o client importando o primeiro endereço, desligue "Client signature required" e adicione o mapper Group list com o nome `groups`, sem o caminho completo. `metadata` é `https://<keycloak>/realms/<realm>/protocol/saml/descriptor` |

Se os grupos chegam em um atributo com outro nome, diga qual em `"saml": {"metadata": "…", "groups": "<atributo>"}`. Quando o provedor troca o certificado, o servidor lê os metadados de novo sozinho; com arquivo, troque o arquivo. A entrada começa sempre pelo botão SSO do `<name>`, não pelo painel do provedor. Se ela for recusada, o motivo está em `<name> daemon logs`.

### Servidor para um time
Instale o servidor com o domínio, como acima, e complete o `~/.<name>/config.json` da conta dele:

```json
{"sandbox": "docker", "server": {
  "url": "https://agentes.empresa.com", "folders": ["/srv/projetos"], "scim": "SCIM_TOKEN", "sso": {"...": "como acima"}}}
```

Cada pessoa vê só as próprias sessões e só trabalha em `folders`; um `admin` vê todas. Mantenha o sandbox ligado: sem ele, um `operator` age com os direitos da conta do servidor. `scim` é opcional: com ele, o diretório da empresa cria e desativa as pessoas em `https://agentes.empresa.com/scim/v2`, e quem é desativado sai na hora.

Os segredos (`SSO_SECRET`, `SCIM_TOKEN`) ficam em `/etc/<name>.env`, uma linha `NOME=valor` para cada, em um arquivo que só o root lê. `sudo systemctl restart <name>` aplica as mudanças.

## Sandbox
Com `"sandbox": "docker"` no `config.json`, os comandos do agente rodam em um container que só enxerga a pasta do projeto: sem acesso ao resto do computador, às suas variáveis nem às chaves. Precisa do Docker (ou `"podman"`). Para ajustar, use um objeto: `{"runtime": "docker", "image": "node:24", "network": "off", "memory": "4g", "environment": ["CI"]}`. No computador ele vem desligado; o `<name> server` liga o Docker se você ainda não escolheu.

Em uma tarefa do quadro, os comandos que ficam dentro do container rodam sem pedir aprovação durante a construção; `git push`, pull requests, deploys e comandos que citam uma credencial continuam pedindo. A rede do container vem ligada, então um comando pode enviar o código da tarefa para fora: use `"network": "off"` para impedir. Os containers das sessões não alcançam uns aos outros; `"network": "shared"` volta à rede padrão do Docker. Para aprovar cada comando, ponha `"sandbox_commands": "ask"` no `config.json`.

## Página web
Com `/web`, o programa abre no navegador a página web de um plugin instalado, como o quadro de tarefas do fluxo de desenvolvimento. A página roda em segundo plano, só neste computador, e volta sozinha se cair; `/web stop` a encerra. `<name> daemon status` mostra o que roda em segundo plano, e `<name> daemon stop`, `restart` e `logs` o encerram, reiniciam e mostram o registro dele.

## Custo sob controle
`/status` mostra quanto cada conversa, agente e tarefa custou.

## Métricas
`/metrics` soma todas as sessões salvas e mostra quatro abas: **Agente** (cache, tokens, passos e chamadas de ferramentas por tarefa, erros, guardrails acionados, intervenção humana, compactação e memória), **Tarefas** (resolução, custo por tarefa resolvida, tempo até resolução, tempo de planejamento e por que cada tarefa parou), **Entrega** (PRs abertos pelo agente, aceitação, tempo de revisão, edição humana, regressão e retrabalho dos commits do agente, lidos com `git` e `gh`) e **Código** (linhas de código, densidade de code smells e de vulnerabilidades SAST, churn). Regressão é um commit do agente que foi revertido; retrabalho, um conserto de outra pessoa nos mesmos arquivos em até 14 dias; edição humana, os commits enviados ao PR depois de aberto. O período padrão é de 30 dias: `/metrics 7d`, `/metrics 48h`, `/metrics all` ou `/metrics session`.

As chamadas de ferramentas dos subagentes entram nas contas (a linha **Por subagentes** mostra a parte deles). Todo commit que o agente faz, mesmo dentro de um script ou de um comando em segundo plano, leva o trailer `Co-authored-by: <Name> <<name>@agent.invalid>` (o nome e o e-mail vêm da linha `coauthor` do `brand.toml`): um hook `prepare-commit-msg` instalado em `~/.<name>/git-hooks/` o acrescenta e depois chama os hooks do próprio repositório, e um `!git commit` seu continua só seu; é por ele que a aba **Entrega** reconhece os commits do agente nos repositórios do workspace, mesmo os feitos com `-q`; num pull request, um commit com esse coautor também não conta como edição humana.

As densidades vêm de um conector configurado em `/tools`. Diga ao `config.json` onde está cada contagem:

```json
"metrics": {
  "smells": {"service": "sonarqube", "path": "/api/measures/component?component=<projeto>&metricKeys=code_smells", "field": "component.measures.0.value"},
  "vulnerabilities": {"service": "veracode", "path": "/appsec/v2/applications/<guid>/findings?scan_type=STATIC&size=1", "field": "page.total_elements"}
}
```

## Log
Para investigar uma conexão que falhou, inicie com `<NAME>_LOG_LEVEL=debug <name>` e veja `~/.<name>/logs/<name>.log`. Os níveis são `error` (só as chamadas recusadas ou com falha), `info` (uma linha por chamada) e `debug` (também os headers e o começo de cada resposta). Tokens, cookies e senhas aparecem como `[hidden]`. Apague o arquivo quando terminar.

---

# Fluxo do prompt

O que acontece quando você envia uma mensagem:

1. **Entender** — o agente lê o pedido, o contexto do projeto, as regras do repositório e a memória.
2. **Investigar** — agentes exploram o código e as ferramentas conectadas em busca do que importa.
3. **Perguntar** — o que não dá para decidir sozinho vira uma pergunta clara para você.
4. **Planejar** — quando a mudança pede, um plano é apresentado para aprovação.
5. **Executar** — o trabalho é feito num espaço isolado, nunca direto no código principal.
6. **Verificar** — o agente roda os testes e confere o resultado antes de dizer que terminou.
7. **Responder** — você recebe o que foi feito, o que foi verificado e o que ficou em aberto.

## Fluxo agêntico

O fluxo de desenvolvimento do time (da descoberta e da história até o pull request, com `/task <id da tarefa>`, os agentes que planejam, implementam e revisam, a investigação de incidentes, o `/init` que prepara cada repositório, o hook que congela os testes de aceite, a Action que revisa pull requests e os conectores do Jira, Confluence, Zephyr, SonarQube, Veracode, Figma, Datadog, GitHub, AWS e outros) vem dentro do programa, em [`native/development-workflow/`](native/development-workflow/README.md). Não precisa instalar nada.

O agente nunca faz merge, nunca faz deploy e nunca corrige produção sozinho: essas decisões são sempre de uma pessoa.
