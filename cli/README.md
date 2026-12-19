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

1. Instale o [Rust](https://rustup.rs) e o `git`.
2. Baixe o projeto e compile:

   ```sh
   git clone https://github.com/brunozilio/beta.git
   cd beta
   make compile
   ```

   O repositório traz tudo junto: o núcleo (contratos, engine e SDK), o motor de workflows e este terminal, que fica na pasta `cli/`. Os comandos `make` rodam na raiz.

   O `make compile` instala o programa, o board do fluxo de desenvolvimento (`<name>-board`, quando o [Bun](https://bun.sh) está no PATH) e os plugins da pasta `cli/plugins/`: o time `agency` e os provedores de IA. Para instalar só alguns, use `make compile CHOSEN="provider-claude agency"`; para nenhum, `make compile CHOSEN=`. Eles vão para `~/.<name>/plugins`: neste README, `<name>` é o nome do programa no `brand.toml`, `~/.<name>` a pasta dele e `<NAME>_*` as variáveis dele.

3. Pronto: o comando `<name>` fica em `~/.local/bin` (ponha essa pasta no seu `PATH` se ainda não estiver).

4. Os plugins dos provedores já vêm com o `make compile`; se você escolheu outros com `CHOSEN`, instale pelo menos um, sem ele o programa não tem com quem falar (veja [Provedores](#provedores)).

## Provedores

O programa não traz nenhum provedor embutido: cada provedor de IA é um plugin da pasta `cli/plugins/`, e é preciso ter pelo menos um instalado. O `make compile` já instala todos:

| Provedor | Plugin |
|---|---|
| Qualquer API compatível com a da OpenAI (OpenRouter, Ollama, LM Studio…) | [`provider-openai-compatible`](plugins/provider-openai-compatible) |
| Claude | [`provider-claude`](plugins/provider-claude) |
| Kiro | [`provider-kiro`](plugins/provider-kiro) |
| ChatGPT | [`provider-chatgpt`](plugins/provider-chatgpt) |
| Grok | [`provider-grok`](plugins/provider-grok) |
| GitHub Copilot | [`provider-github-copilot`](plugins/provider-github-copilot) |
| Antigravity | [`provider-antigravity`](plugins/provider-antigravity) |

Para instalar só um, sem compilar o repositório, basta um comando; o plugin vai para `~/.<name>/plugins/provider-<nome>/` e entra na próxima vez que o programa abrir:

```sh
<name> plugins install brunozilio/beta/provider-claude
```

## Plugins com um comando

`<name> plugins install <dono/repositório>`, ou `<dono/repositório>/<plugin>` quando o repositório tem vários (ou `/plugins install` dentro do programa) baixa do release no GitHub o binário pronto para a sua máquina (Linux ou macOS, x64 ou arm64), confere o `checksums.txt` do mesmo release e instala o plugin. Sem binário para a sua máquina, ele clona o repositório na tag e compila (precisa do Rust). Um endereço `https://` de outro servidor git também serve.

Todos os provedores de uma vez:

```sh
for plugin in openai-compatible claude chatgpt grok github-copilot kiro antigravity; do
  <name> plugins install "brunozilio/beta/provider-$plugin"
done
```

`<name> plugins list` mostra os instalados, `<name> plugins update <nome>` leva um plugin ao último release e `<name> plugins remove <nome>` o remove. O que muda vale a partir do próximo início do programa.

Depois, `/connect` conecta o provedor e `/plugins` lista os plugins instalados. Se você instalou um provedor de um repositório `beta-provider-*`, instale de novo com o comando acima: o `update` ainda olharia para o repositório antigo. Se você tinha o plugin `kiro` desta pasta `plugins/` instalado, apague `~/.<name>/plugins/kiro`: o `provider-kiro` o substitui. Se você tinha o plugin `development-workflow` instalado, remova com `<name> plugins remove development-workflow`: o fluxo agora vem dentro do programa, e as skills, agentes e ferramentas do plugin antigo ficariam de fora por já existirem.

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

## Conectar um provedor

Na primeira vez, escolha qual IA o agente vai usar:

```
/connect
```

Escolha o provedor, faça o login com a sua conta e depois escolha o modelo com `/model`.

## Conectar uma ferramenta

Ligue o agente aos serviços do seu time:

```
/tools
```

Escolha o serviço (Jira, Confluence, Zephyr, Figma, SonarQube, Datadog, Veracode, ou qualquer servidor MCP) e siga os passos na tela. Os serviços do fluxo vêm junto com o programa, e `/plugins` mostra os plugins instalados. As credenciais ficam guardadas só na sua máquina.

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

## Browser
Com `/browser`, o agente usa o seu Chrome para validar uma tela como uma pessoa faria: navega, clica, lê a página e tira screenshots.

## Memória
O agente lembra das suas preferências e correções de uma sessão para outra, e organiza essa memória sozinho.

## Habilidades do time
Cada time ensina o agente do seu jeito, com skills e agentes próprios guardados no repositório e compartilhados com todos.

## Vigias
Com `/watch`, o agente acompanha alertas e eventos mesmo com o terminal fechado, e investiga cada um sozinho.

## Sessões em segundo plano
As sessões rodam no daemon do `<name>`, e o terminal é só a janela delas: feche a janela e o agente continua; `<name> --resume <id>` volta para ela. `/exit` ou `ctrl+c` no campo vazio encerram a sessão.

Mande uma conversa para o fundo com `/background` e continue trabalhando em outra. A lista de sessões mostra o que está rodando, o que terminou e o que precisa de você.

## Controle remoto
Com `/remote-control`, acompanhe e conduza as sessões pelo celular.

## Sessões no navegador
`<name> web` abre as suas sessões no navegador: converse, aprove comandos e acompanhe o que o agente faz. Para dar acesso a outra pessoa, use `<name> access add <nome> viewer|approver|operator|admin` e passe a chave a ela.

Em um servidor, rode `<name> server`. Ele só escuta no próprio computador; do seu, abra um túnel com `ssh -L 4749:127.0.0.1:4749 servidor` e rode `<name> web` no servidor para receber o link. Para publicar com endereço próprio, ponha na frente um proxy com TLS, como o Caddy, e diga o endereço em `config.json`: `"server": {"url": "https://agentes.empresa.com"}`.

### Login da empresa
O servidor aceita a conta da empresa por OpenID Connect: Entra ID (Azure AD), ADFS, Okta, Google Workspace, Keycloak e outros. Cadastre um aplicativo web no provedor com o endereço de retorno `https://agentes.empresa.com/api/sso/back` e diga quem entra com qual papel:

```json
{"server": {"url": "https://agentes.empresa.com", "sso": {
  "issuer": "https://login.microsoftonline.com/<tenant>/v2.0", "client": "<id do aplicativo>", "secret": "SSO_SECRET",
  "roles": {"<grupo dos devs>": "operator", "<grupo dos líderes>": "admin"}}}}
```

`secret` é o nome da variável de ambiente que guarda o segredo. Quem não está em nenhum grupo da lista não entra. Para SAML ou LDAP, ponha um Keycloak ou Dex no meio. Entradas e ações ficam em `~/.<name>/logs/audit.jsonl`.

### Servidor para um time
Em um servidor Linux com Docker, crie uma conta só para ele e uma pasta com os projetos. No `config.json` dessa conta:

```json
{"sandbox": "docker", "server": {
  "url": "https://agentes.empresa.com", "folders": ["/srv/projetos"], "scim": "SCIM_TOKEN", "sso": {"...": "como acima"}}}
```

Cada pessoa vê só as próprias sessões e só trabalha em `folders`; um `admin` vê todas. Mantenha o sandbox ligado: sem ele, um `operator` age com os direitos da conta do servidor. `scim` é opcional: com ele, o diretório da empresa cria e desativa as pessoas em `https://agentes.empresa.com/scim/v2`, e quem é desativado sai na hora. Depois de mudar o `config.json`, reinicie o serviço.

Para ficar sempre no ar, um serviço do systemd (`/etc/systemd/system/agentes.service`), com os segredos em um arquivo que só o root lê:

```ini
[Unit]
After=network-online.target docker.service
[Service]
User=agentes
EnvironmentFile=/etc/agentes.env
ExecStart=/usr/local/bin/<name> server
Restart=always
[Install]
WantedBy=multi-user.target
```

E o Caddy na frente, que cuida do certificado:

```
agentes.empresa.com {
    reverse_proxy 127.0.0.1:4749
}
```

## Sandbox
Com `"sandbox": "docker"` no `config.json`, os comandos do agente rodam em um container que só enxerga a pasta do projeto: sem acesso ao resto do computador, às suas variáveis nem às chaves. Precisa do Docker (ou `"podman"`). Para ajustar, use um objeto: `{"runtime": "docker", "image": "node:24", "network": "off", "memory": "4g", "environment": ["CI"]}`. No computador ele vem desligado; o `<name> server` liga o Docker se você ainda não escolheu.

## Página web
Com `/web`, o programa abre no navegador a página web de um plugin instalado, como o quadro de tarefas do fluxo de desenvolvimento. A página roda em segundo plano, só neste computador, e volta sozinha se cair; `/web stop` a encerra. `<name> daemon status` mostra o que roda em segundo plano, e `<name> daemon stop`, `restart` e `logs` o encerram, reiniciam e mostram o registro dele.

## Custo sob controle
`/status` mostra quanto cada conversa, agente e tarefa custou.

## Métricas
`/metrics` soma todas as sessões salvas e mostra quatro abas: **Agente** (cache, tokens, passos e chamadas de ferramentas por tarefa, erros, guardrails acionados, intervenção humana, compactação e memória), **Tarefas** (resolução, custo por tarefa resolvida, tempo até resolução, tempo de planejamento e por que cada tarefa parou), **Entrega** (PRs abertos pelo agente, aceitação, tempo de revisão, edição humana, regressão e retrabalho dos commits do agente, lidos com `git` e `gh`) e **Código** (linhas de código, densidade de code smells e de vulnerabilidades SAST, churn). O período padrão é de 30 dias: `/metrics 7d`, `/metrics 48h`, `/metrics all` ou `/metrics session`.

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

O fluxo de desenvolvimento do time (da descoberta e da história até o pull request, com `/task <id da tarefa>`, os agentes que planejam, implementam e revisam, a investigação de incidentes, o `/init` que prepara cada repositório, o hook que congela os testes de aceite, a Action que revisa pull requests e os conectores do Jira, Confluence, Zephyr, SonarQube, Veracode, Figma e Datadog) vem dentro do programa, em [`native/development-workflow/`](native/development-workflow/README.md). Não precisa instalar nada.

O agente nunca faz merge, nunca faz deploy e nunca corrige produção sozinho: essas decisões são sempre de uma pessoa.
