<p align="center">
  <img width="1024" alt="Beta: um sistema agêntico no terminal que leva a tarefa da ideia ao pull request" src="assets/banner.png" />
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

# Beta

**Um sistema agêntico que leva uma tarefa da ideia até o pull request, com você no controle de cada decisão.**

O Beta é um time de agentes de IA que trabalha no seu terminal. Ele lê o código, conversa com você, consulta as ferramentas da empresa (tracker, wiki, design, testes, observabilidade) e conduz o trabalho de ponta a ponta: escreve a história, especifica, testa, implementa, revisa e entrega. Em cada etapa importante, ele para e espera a aprovação de uma pessoa.

- **Agêntico de verdade**: um agente principal planeja e coordena agentes especialistas que pesquisam, implementam e revisam em paralelo.
- **Humano no comando**: nada vai para o tracker, para o código ou para produção sem a aprovação de quem é responsável.
- **Rigor proporcional ao risco**: tarefas simples andam rápido; mudanças sensíveis ganham plano, revisão extra e rollback.
- **Seguro por padrão**: o código principal nunca é alterado direto, segredos nunca aparecem na conversa e conteúdo de terceiros nunca vira instrução.
- **Escolha o seu modelo**: funciona com qualquer API compatível com a da OpenAI e, por plugin, com Claude, Kiro, ChatGPT, Grok, GitHub Copilot e Antigravity (veja [Provedores](#provedores)).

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

   O `make compile` instala o programa e os plugins da pasta `plugins/`: as ferramentas `jira`, `confluence`, `zephyr`, `figma`, `sonarqube`, `datadog` e `veracode` e o time `agency`. Para instalar só alguns, use `make compile CHOSEN="jira confluence"`; para nenhum, `make compile CHOSEN=`. Se você trocou o nome no `brand.toml`, eles vão para a pasta desse nome (`~/.<nome>/plugins`).

3. Pronto: o comando `beta` fica disponível no seu terminal.

4. Instale o plugin do provedor que você vai usar (veja [Provedores](#provedores)).

## Provedores

O programa traz só o provedor `compatible` (qualquer API compatível com a da OpenAI, por chave). Cada outro provedor de IA é um plugin num repositório próprio:

| Provedor | Repositório |
|---|---|
| Claude | https://github.com/brunozilio/beta-provider-claude |
| Kiro | https://github.com/brunozilio/beta-provider-kiro |
| ChatGPT | https://github.com/brunozilio/beta-provider-chatgpt |
| Grok | https://github.com/brunozilio/beta-provider-grok |
| GitHub Copilot | https://github.com/brunozilio/beta-provider-github-copilot |
| Antigravity | https://github.com/brunozilio/beta-provider-antigravity |

Para instalar um, clone o repositório e rode `make compile` nele; o plugin vai para `~/.beta/plugins/provider-<nome>/` e entra na próxima vez que o `beta` abrir:

```sh
git clone https://github.com/brunozilio/beta-provider-claude.git
cd beta-provider-claude
make compile
```

Depois, `/connect` conecta o provedor e `/plugins` lista os plugins instalados. Se você tinha o plugin `kiro` desta pasta `plugins/` instalado, apague `~/.beta/plugins/kiro`: o `provider-kiro` o substitui.

---

# Como usar

Abra o terminal na pasta do seu projeto e digite:

```sh
beta
```

Escreva o que você precisa em linguagem natural. Digite `/` a qualquer momento para ver todos os comandos.

## Preparar um repositório

Na pasta do repositório, `beta init` cria a pasta `.agents/` do time: o `.gitignore`, um `settings.json` com as chaves que um repositório pode definir (`connectors`, `hooks`, `environment`, `lsp`, `worktree_exceptions`) e as skills e os agentes do fluxo, para o time editar. Ele nunca sobrescreve um arquivo que já existe. Depois, faça commit da pasta.

```sh
beta init
```

## Clonar repositórios

Sem abrir uma sessão, o Beta clona do GitHub para a pasta atual. Com `*` no nome, ele clona todos os repositórios do dono que casam com o padrão:

```sh
beta git clone repo/sigla-*
beta git clone myorg/repo
```

Quando mais de um repositório casa com o padrão, abre uma lista com todos marcados: desmarque com espaço ou enter os que você não quer e escolha **Clone**. Ele usa o `gh` (faça `gh auth login` uma vez) e pula as pastas que já existem. No zsh, ponha o padrão entre aspas ou use `alias beta='noglob beta'`.

## Falar com as sessões de fora

Um agente de outro programa, ou você num terminal, fala com as sessões do Beta sem abrir uma sessão. A carta chega mesmo a uma sessão fechada: o Beta avisa ao abrir o workspace e a entrega no `/resume`.

```sh
beta mail list --here                             # sessões daqui: estado, tarefa, workspace e título
beta mail send --worktree .agents/worktrees/SIS-12 --from revisor "rebase na main antes de entregar"
beta mail read --as revisor --follow              # as respostas, conforme chegam
```

`beta mail --help` explica cada comando. Quem chega de fora não precisa conhecer o Beta: cada pasta `.agents/worktrees/` ganha um `README.md` dizendo de quem são os worktrees e como falar com a sessão, e o `AGENTS.md` que o `/init` escreve traz os mesmos comandos. `--to <id>` manda para uma sessão pelo id; `--json` em `list` e `read` dá uma linha JSON por item. O agente da sessão lê a carta como vinda de outro agente, nunca como aprovação sua, e responde com `send_message` para o nome de quem mandou.

## Conectar um provedor

Na primeira vez, escolha qual IA o Beta vai usar:

```
/connect
```

Escolha o provedor, faça o login com a sua conta e depois escolha o modelo com `/model`.

## Conectar uma ferramenta

Ligue o Beta aos serviços do seu time:

```
/tools
```

Escolha o serviço (Jira, Confluence, Zephyr, Figma, SonarQube, Datadog, Veracode, ou qualquer servidor MCP) e siga os passos na tela. Cada serviço vem de um plugin, instalado junto com o programa pelo `make compile`, e `/plugins` mostra os plugins instalados. As credenciais ficam guardadas só na sua máquina.

## Revisar pull requests no CI

O Beta revisa cada pull request numa GitHub Action, sem instalar nada no runner: a Action baixa o binário Linux do release, roda `beta -p` e comenta a revisão no pull request. A chave fica nos secrets do repositório e entra por variável de ambiente; nada é gravado em disco.

```yaml
name: review
on: pull_request
permissions:
  contents: read
  pull-requests: write
jobs:
  review:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: brunozilio/beta-cli@main
        env:
          COMPATIBLE_API_KEY: ${{ secrets.OPENROUTER_API_KEY }}
          COMPATIBLE_BASE_URL: https://openrouter.ai/api/v1
        with:
          model: compatible:anthropic/claude-opus-5.5
          settings: |
            language=Portuguese
```

`COMPATIBLE_API_KEY` conecta qualquer API compatível com a da OpenAI e `COMPATIBLE_BASE_URL` diz onde ela está (sem ela, a da OpenAI). Com o plugin do provedor instalado, a chave de cada um também conecta por variável: `ANTHROPIC_API_KEY` (Claude), `OPENAI_API_KEY` (ChatGPT), `XAI_API_KEY` (Grok) e `GEMINI_API_KEY` (Antigravity); `CLAUDE_CODE_OAUTH_TOKEN` e `COPILOT_GITHUB_TOKEN` emprestam um login. Para qualquer provedor com login OAuth (ChatGPT, Grok, Antigravity, Kiro...), faça o login numa pasta só para o CI e exporte-o:

```sh
BETA_HOME=~/.beta-ci beta            # /connect openai, depois /exit
BETA_HOME=~/.beta-ci beta sign-in openai | gh secret set BETA_SIGN_IN_OPENAI
```

e passe `BETA_SIGN_IN_OPENAI: ${{ secrets.BETA_SIGN_IN_OPENAI }}` no `env` do passo. O login é renovado em memória a cada execução; um provedor que troca o refresh token a cada renovação invalida o secret depois da primeira. `prompt` troca o pedido padrão, `settings` passa um `--setting` por linha, `version` fixa o release (troque `main` no `uses` por uma tag para fixar também a Action) e `comment: false` deixa a revisão só no resumo do job. O agente só lê: no modo `default` sem ninguém para aprovar, toda edição e todo comando que não seja leitura são recusados. Pull requests vindos de forks não recebem os secrets, então a revisão não roda neles.

---

# Funcionalidades

## Time de agentes
Um agente principal coordena especialistas: um que explora o código, um que planeja, um que implementa e três revisores (especificação, qualidade e segurança). Eles trabalham em paralelo e você acompanha cada um.

## Modo plano
Com `shift+tab`, o Beta só lê e pensa: entende o pedido, faz as perguntas que faltam e apresenta um plano para você aprovar antes de mexer em qualquer coisa.

## Navegação de código (LSP)
O Beta entende o código como uma IDE: sabe onde cada função é definida, quem a usa e quais erros existem, em Java, Python e TypeScript. Instale com `/lsp`.

## Browser
Com `/browser`, o Beta usa o seu Chrome para validar uma tela como uma pessoa faria: navega, clica, lê a página e tira screenshots.

## Memória
O Beta lembra das suas preferências e correções de uma sessão para outra, e organiza essa memória sozinho.

## Habilidades do time
Cada time ensina o Beta do seu jeito, com skills e agentes próprios guardados no repositório e compartilhados com todos.

## Vigias
Com `/watch`, o Beta acompanha alertas e eventos mesmo com o terminal fechado, e investiga cada um sozinho.

## Sessões em segundo plano
Mande uma conversa para o fundo com `/background` e continue trabalhando em outra. A lista de sessões mostra o que está rodando, o que terminou e o que precisa de você.

## Controle remoto
Com `/remote-control`, acompanhe e conduza as sessões pelo celular.

## Custo sob controle
`/status` mostra quanto cada conversa, agente e tarefa custou.

## Métricas
`/metrics` soma todas as sessões salvas e mostra quatro abas: **Agente** (cache, tokens, passos e chamadas de ferramentas por tarefa, erros, guardrails acionados, intervenção humana, compactação e memória), **Tarefas** (resolução, custo por tarefa resolvida, tempo até resolução, tempo de planejamento e por que cada tarefa parou), **Entrega** (PRs abertos pelo agente, aceitação, tempo de revisão, edição humana, regressão e retrabalho dos commits do agente, lidos com `git` e `gh`) e **Código** (linhas de código, densidade de code smells e de vulnerabilidades SAST, churn). O período padrão é de 30 dias: `/metrics 7d`, `/metrics 48h`, `/metrics all` ou `/metrics session`.

As chamadas de ferramentas dos subagentes entram nas contas (a linha **Por subagentes** mostra a parte deles). Todo commit que o agente faz, mesmo dentro de um script ou de um comando em segundo plano, leva o trailer `Co-authored-by: Beta <beta@agent.invalid>` (o nome e o e-mail vêm da linha `coauthor` do `brand.toml`): um hook `prepare-commit-msg` instalado em `~/.beta/git-hooks/` o acrescenta e depois chama os hooks do próprio repositório, e um `!git commit` seu continua só seu; é por ele que a aba **Entrega** reconhece os commits do agente nos repositórios do workspace, mesmo os feitos com `-q`; num pull request, um commit com esse coautor também não conta como edição humana.

As densidades vêm de um conector configurado em `/tools`. Diga ao `config.json` onde está cada contagem:

```json
"metrics": {
  "smells": {"service": "sonarqube", "path": "/api/measures/component?component=<projeto>&metricKeys=code_smells", "field": "component.measures.0.value"},
  "vulnerabilities": {"service": "veracode", "path": "/appsec/v2/applications/<guid>/findings?scan_type=STATIC&size=1", "field": "page.total_elements"}
}
```

## Log
Para investigar uma conexão que falhou, inicie com `BETA_LOG_LEVEL=debug beta` e veja `~/.beta/logs/beta.log`. Os níveis são `error` (só as chamadas recusadas ou com falha), `info` (uma linha por chamada) e `debug` (também os headers e o começo de cada resposta). Tokens, cookies e senhas aparecem como `[hidden]`. Apague o arquivo quando terminar.

---

# Fluxo do prompt

O que acontece quando você envia uma mensagem:

1. **Entender** — o Beta lê o pedido, o contexto do projeto, as regras do repositório e a memória.
2. **Investigar** — agentes exploram o código e as ferramentas conectadas em busca do que importa.
3. **Perguntar** — o que não dá para decidir sozinho vira uma pergunta clara para você.
4. **Planejar** — quando a mudança pede, um plano é apresentado para aprovação.
5. **Executar** — o trabalho é feito num espaço isolado, nunca direto no código principal.
6. **Verificar** — o Beta roda os testes e confere o resultado antes de dizer que terminou.
7. **Responder** — você recebe o que foi feito, o que foi verificado e o que ficou em aberto.

## Fluxo agêntico

Para uma tarefa do tracker, um único comando conduz tudo, parando em cada aprovação humana:

```
/task <id da tarefa>
```

```
/discover → /story → /spec → /scenarios → /automate → /implement → /mutation → /review → /deliver
```

| Etapa | O que acontece | Quem aprova |
|---|---|---|
| `/discover` | Mede na escala DD6 quanta descoberta o problema pede e conduz as sessões | Quem pediu, exceto quando a descoberta é pulada |
| `/story` | Escreve a história com o PO, com critérios de aceite claros | PO |
| `/spec` | Especifica a mudança a partir da descoberta e avalia o risco na escala CIRK | Dev |
| `/scenarios` | Transforma a spec em casos de teste | QA |
| `/automate` | Escreve os testes de aceite antes do código | — |
| `/implement` | Implementa até todos os testes passarem | Dev, quando o risco pede |
| `/mutation` | Confere se os testes realmente pegam erros | — |
| `/review` | Três revisores independentes leem a mudança | — |
| `/deliver` | Abre o pull request | Uma pessoa faz o merge |

Além da tarefa individual:

| Comando | Para quê |
|---|---|
| `/incident` | Investiga um incidente de produção e escreve o bug com a causa provável |
| `/validate` | Roda os cenários em homologação e entrega as evidências ao QA |
| `/release` | Prepara a release |
| `/cross-specs` | Cruza as specs abertas e aponta conflitos |
| `/retro` | Mede a semana e transforma o que deu errado em melhoria |

O Beta nunca faz merge, nunca faz deploy e nunca corrige produção sozinho: essas decisões são sempre de uma pessoa.
