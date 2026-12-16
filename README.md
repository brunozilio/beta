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

O programa é um agente que trabalha no seu terminal: lê o código, conversa com você, planeja, edita, roda comandos e testes, e para e espera a sua aprovação antes do que importa. O resto vem de plugins, instalados com `<name> plugins install`: o fluxo de desenvolvimento que leva a tarefa da ideia até o pull request ([brunozilio/beta-development-workflow](https://github.com/brunozilio/beta-development-workflow)), os provedores de IA e os conectores das ferramentas da empresa (tracker, wiki, design, testes, observabilidade).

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
   git clone https://github.com/brunozilio/beta-cli.git
   cd beta-cli
   make compile
   ```

   O núcleo (contratos, engine e SDK) fica em https://github.com/brunozilio/beta e entra como dependência por tag do git, baixada pelo `cargo` na primeira compilação.

   O `make compile` instala o programa e os plugins da pasta `plugins/`: o time `agency`. Para instalar só alguns, use `make compile CHOSEN="agency"`; para nenhum, `make compile CHOSEN=`. Eles vão para `~/.<name>/plugins`: neste README, `<name>` é o nome do programa no `brand.toml`, `~/.<name>` a pasta dele e `<NAME>_*` as variáveis dele.

3. Pronto: o comando `<name>` fica em `~/.local/bin` (ponha essa pasta no seu `PATH` se ainda não estiver).

4. Instale o plugin de pelo menos um provedor, sem ele o programa não tem com quem falar (veja [Provedores](#provedores)).

## Provedores

O programa não traz nenhum provedor embutido: cada provedor de IA é um plugin num repositório próprio, e é preciso instalar pelo menos um:

| Provedor | Repositório |
|---|---|
| Qualquer API compatível com a da OpenAI (OpenRouter, Ollama, LM Studio…) | https://github.com/brunozilio/beta-provider-openai-compatible |
| Claude | https://github.com/brunozilio/beta-provider-claude |
| Kiro | https://github.com/brunozilio/beta-provider-kiro |
| ChatGPT | https://github.com/brunozilio/beta-provider-chatgpt |
| Grok | https://github.com/brunozilio/beta-provider-grok |
| GitHub Copilot | https://github.com/brunozilio/beta-provider-github-copilot |
| Antigravity | https://github.com/brunozilio/beta-provider-antigravity |

Para instalar um, basta um comando; o plugin vai para `~/.<name>/plugins/provider-<nome>/` e entra na próxima vez que o programa abrir:

```sh
<name> plugins install brunozilio/beta-provider-claude
```

## Plugins com um comando

`<name> plugins install <dono/repositório>` (ou `/plugins install` dentro do programa) baixa do release no GitHub o binário pronto para a sua máquina (Linux ou macOS, x64 ou arm64), confere o `checksums.txt` do mesmo release e instala o plugin. Sem binário para a sua máquina, ele clona o repositório na tag e compila com `make compile` (precisa do Rust). `@<tag>` fixa uma versão; um endereço `https://` de outro servidor git também serve.

Os provedores e o fluxo de desenvolvimento de uma vez:

```sh
for repo in brunozilio/beta-provider-openai-compatible brunozilio/beta-provider-claude brunozilio/beta-provider-chatgpt brunozilio/beta-provider-grok brunozilio/beta-provider-github-copilot brunozilio/beta-provider-kiro brunozilio/beta-provider-antigravity brunozilio/beta-development-workflow; do
  <name> plugins install "$repo"
done
```

`<name> plugins list` mostra os instalados, `<name> plugins update <nome>` leva um plugin ao último release e `<name> plugins remove <nome>` o remove. O que muda vale a partir do próximo início do programa.

Depois, `/connect` conecta o provedor e `/plugins` lista os plugins instalados. Se você tinha o plugin `kiro` desta pasta `plugins/` instalado, apague `~/.<name>/plugins/kiro`: o `provider-kiro` o substitui.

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

Escolha o serviço (Jira, Confluence, Zephyr, Figma, SonarQube, Datadog, Veracode, ou qualquer servidor MCP) e siga os passos na tela. Os serviços do fluxo vêm do plugin `development-workflow` (`<name> plugins install brunozilio/beta-development-workflow`), e `/plugins` mostra os plugins instalados. As credenciais ficam guardadas só na sua máquina.

## Revisar pull requests no CI

A GitHub Action que revisa cada pull request com `<name> -p` e os revisores de qualidade e de segurança vem com o plugin do fluxo de desenvolvimento: veja o README do [brunozilio/beta-development-workflow](https://github.com/brunozilio/beta-development-workflow).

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
Mande uma conversa para o fundo com `/background` e continue trabalhando em outra. A lista de sessões mostra o que está rodando, o que terminou e o que precisa de você.

## Controle remoto
Com `/remote-control`, acompanhe e conduza as sessões pelo celular.

## Página web
Com `/web`, o programa abre no navegador a página web de um plugin instalado, como o quadro de tarefas do fluxo de desenvolvimento. A página roda em segundo plano, só neste computador; `/web stop` a encerra.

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

O fluxo de desenvolvimento do time (da descoberta e da história até o pull request, com `/task <id da tarefa>`, os agentes que planejam, implementam e revisam, a investigação de incidentes, o `/init` que prepara cada repositório, o hook que congela os testes de aceite, a Action que revisa pull requests e os conectores do Jira, Confluence, Zephyr, SonarQube, Veracode, Figma e Datadog) é um plugin, no repositório [brunozilio/beta-development-workflow](https://github.com/brunozilio/beta-development-workflow). O programa não conhece nada dele e funciona inteiro sem ele. Instale com:

```sh
<name> plugins install brunozilio/beta-development-workflow
```

O agente nunca faz merge, nunca faz deploy e nunca corrige produção sozinho: essas decisões são sempre de uma pessoa.
