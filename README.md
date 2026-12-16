# Fluxo de desenvolvimento

Plugin do [agente de terminal](https://github.com/brunozilio/beta-cli) com o fluxo de desenvolvimento: as skills que levam uma tarefa da ideia ao pull request, os agentes revisores e de SRE que elas chamam, e os conectores das ferramentas que o fluxo consulta (tracker, wiki, testes, qualidade, segurança, design e observabilidade).

O CLI continua completo sem ele: o agente principal, o modo plano, o agente de exploração e as skills genéricas (`commit`, `run-and-check`, `browser-tools`, `consolidate-memory`, `stop-slop`) ficam no programa, que não conhece nada do fluxo. Este plugin acrescenta o fluxo do time, inteiro: as skills, os agentes, as ferramentas, o hook que congela os testes de aceite, o modelo de revisão e a Action que revisa pull requests.

## O que ele oferece

| Tipo | Itens |
|---|---|
| Skills | `task`, `discover`, `story`, `spec`, `scenarios`, `automate`, `implement`, `mutation`, `review`, `deliver`, `cross-specs`, `release`, `validate`, `retro`, `incident`, `init` |
| Agentes | `plan` (desenha o plano, só lê), `implementer` (faz um passo bem especificado no modelo de execução), `quality_reviewer`, `security_reviewer` e `spec_reviewer` (no modelo de revisão) e `sre` (só lê) |
| Ferramentas | `ServiceMap` (como os repositórios do workspace se conectam e como cada um está montado) e `Present` (mostra numa aba por arquivo o que o `/init` propõe, para uma aprovação) |
| Hook | `frozen`: recusa qualquer edição nos testes de aceite congelados em `.agents/worktrees/<tarefa>.frozen` e na própria lista; `frozen_changed`: depois de cada comando que não só lê, compara os arquivos congelados com o que eram antes e, se algum mudou, entrega ao programa o comando que os restaura pelo git (`git -C <worktree> --literal-pathspecs checkout -- <arquivo>`, que passa pelas permissões como qualquer comando: no modo padrão você aprova), manda o agente parar, restaurar com `git checkout HEAD -- <caminho>` o que o git não restaurar e avisar você, mostra o aviso na tela e, no comando seguinte, diz se cada arquivo voltou a ser como era |
| Modelo | `review`: o modelo dos revisores, escolhido com `/model review <id>`; de preferência outro que não o do autor |
| Conectores (`/tools`) | `atlassian` (Jira e Confluence com uma conta só), `zephyr`, `sonarqube`, `veracode` (com a assinatura HMAC que a API pede), `figma` e `datadog` |
| Vigia (`/watch`) | `datadog-sre`: cada alerta novo do Datadog abre uma investigação com a skill `incident` e o agente `sre` |

Um repositório ou a pessoa que tiver uma skill ou um agente com o mesmo nome em `.agents/` substitui o do plugin. Para adaptar uma etapa, copie o arquivo de `skills/<nome>/SKILL.md` ou `agents/<nome>.md` deste repositório para o `.agents/` do repositório e edite.

## Como instalar

Instale o CLI primeiro (veja o [README dele](https://github.com/brunozilio/beta-cli)). Depois, um comando:

```sh
<name> plugins install brunozilio/beta-development-workflow
```

Ele baixa o binário pronto do release para a sua plataforma (Linux ou macOS, x64 ou arm64), confere o `checksums.txt` e instala em `~/.<name>/plugins/development-workflow/`. Para uma versão fixa, use `brunozilio/beta-development-workflow@v0.2.0`; dentro do CLI, `/plugins install` faz o mesmo. Sem release para a sua plataforma, ele clona o repositório e compila com `make compile` (precisa do Rust). Para compilar à mão:

```sh
git clone https://github.com/brunozilio/beta-development-workflow.git
cd beta-development-workflow
make compile
```

O plugin vale a partir do próximo início do `<name>`; `/plugins` mostra o que ele trouxe.

## Revisar pull requests no CI

O plugin traz uma GitHub Action que revisa cada pull request, sem instalar nada no runner: ela baixa o binário Linux do CLI e o deste plugin dos releases, confere os checksums, roda `<name> -p` com os revisores de qualidade e de segurança e comenta a revisão no pull request. A chave fica nos secrets do repositório e entra por variável de ambiente.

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
      - uses: brunozilio/beta-development-workflow@main
        env:
          COMPATIBLE_API_KEY: ${{ secrets.OPENROUTER_API_KEY }}
          COMPATIBLE_BASE_URL: https://openrouter.ai/api/v1
        with:
          model: compatible:anthropic/claude-opus-5.5
          settings: |
            language=Portuguese
            review_model=compatible:openai/gpt-5
```

`COMPATIBLE_API_KEY` conecta qualquer API compatível com a da OpenAI e `COMPATIBLE_BASE_URL` diz onde ela está. Para outro provedor, instale o plugin dele com a entrada `plugins` (um `dono/repositório[@tag]` por linha, como `brunozilio/beta-provider-claude`) e passe a chave dele no `env`: `ANTHROPIC_API_KEY` (Claude), `OPENAI_API_KEY` (ChatGPT), `XAI_API_KEY` (Grok), `GEMINI_API_KEY` (Antigravity); `CLAUDE_CODE_OAUTH_TOKEN` e `COPILOT_GITHUB_TOKEN` emprestam um login, e `<name> sign-in <provedor>` exporta um login OAuth para um secret (veja o README do CLI). `review_model` escolhe o modelo dos revisores. `prompt` troca o pedido padrão, `settings` passa um `--setting` por linha, `version` fixa o release do CLI, `plugin-version` o deste plugin (troque `main` no `uses` por uma tag para fixar também a Action) e `comment: false` deixa a revisão só no resumo do job. O agente só lê: no modo `default` sem ninguém para aprovar, toda edição e todo comando que não seja leitura são recusados. O que o repositório traz em `.agents/` fica de fora, a não ser com `trust-workspace: true`, que faz os hooks do próprio pull request rodarem no runner: não ligue onde chegam pull requests de forks ou de branches em que você não confia.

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
| `/init` | Prepara cada repositório para o agente: a pasta `.agents/` do time (`.gitignore` e `settings.json`), o `AGENTS.md`, o formatador, o linter, os testes e os git hooks que faltam |
| `/incident` | Investiga um incidente de produção e escreve o bug com a causa provável |
| `/validate` | Roda os cenários em homologação e entrega as evidências ao QA |
| `/release` | Prepara a release |
| `/cross-specs` | Cruza as specs abertas e aponta conflitos |
| `/retro` | Mede a semana e transforma o que deu errado em melhoria |

O CLI nunca faz merge, nunca faz deploy e nunca corrige produção sozinho: essas decisões são sempre de uma pessoa.

## Quadro web

`web/` é um quadro kanban que entrega tarefas ao agente, do Jira ao pull request, sem abrir o terminal. Tudo parte de um projeto; cada tarefa ganha uma pasta em `~/.<name>/board/tasks/<chave>/` com um worktree de cada repositório do projeto, na própria branch, e o agente roda ali num processo `<name> -p --input-format jsonl --output-format jsonl` que fica vivo enquanto o cartão trabalha (fecha depois de 30 minutos parado). Mensagens, aprovações e respostas voltam a esse mesmo processo; depois de fechado, a próxima mensagem retoma a conversa com `--resume`, sem recontar o histórico.

Com o plugin instalado, digite `/web` dentro do `<name>`: ele sobe o quadro em segundo plano, na pasta da sessão, e abre http://127.0.0.1:4747 no navegador. O quadro vem pronto no release do plugin (o programa `board`, ao lado do plugin), então não precisa do Bun; precisa só do `gh` autenticado (`gh auth login`).

Para desenvolver o quadro, com o [Bun](https://bun.sh) e o `<name>` no PATH:

```sh
make board          # ou: cd web && bun server/main.ts
```

### Projetos

O ícone de projetos, no topo da lista de tarefas, abre a tela de projetos. Cada projeto tem:

- **Pastas**: escolhidas pelo seletor de pastas do sistema (macOS, ou Linux com `zenity`) ou digitadas; uma pasta com `.git` é um repositório; uma pasta sem `.git` traz todos os repositórios um nível abaixo dela. A tela mostra os repositórios encontrados, e cada pasta ganha um ícone: GitHub quando o `origin` é do GitHub, git para outro repositório, pasta quando não há repositório nela.
- **Espaço do Jira, espaço do Confluence e projeto do Zephyr**: escolhidos numa lista que o quadro lê com as contas dos conectores `jira` e `zephyr` (o Confluence pela mesma conta do Jira); quando a lista não vem, digita-se a chave (por exemplo `SHOP`). Sincronizar o Jira traz as issues de cada projeto que tem espaço; o agente recebe os três para usar pelos conectores.
- **Contexto**: um editor com barra de formatação (estilo do texto, negrito, itálico, tachado, código, listas, bloco de código, citação, divisória e link) que guarda Markdown; a memória do projeto (contas da AWS, ambientes, convenções). O agente lê no começo de cada tarefa, e o que ele aprende e escreve como `remember: <fato>` na resposta final é acrescentado aqui, com uma nota na conversa. Você pode editar à vontade; não guarde segredos.

Uma tarefa pode ter um projeto ou nenhum, e vir do Jira ou não: o campo do quadro escolhe o projeto ("No project" é uma opção), e uma issue sincronizada fica no projeto cujo espaço do Jira é o prefixo da chave dela. O projeto não muda depois que a tarefa começa. Com projeto, a tarefa ganha um worktree de cada repositório, e os pull requests saem um por repositório que mudou; o cartão vai para Done quando todos forem mergeados. Sem projeto, o agente trabalha numa pasta vazia só dela e, ao terminar, o cartão vai para Review sem pull request. O botão "Opus 5.5 High" abre a lista de modelos (os que o `config.json` do `<name>` nomeia: `model`, `large_model`, `execute_model`, `review_model`, `small_model`) com o esforço num controle de cinco passos; o mesmo aparece na paleta `/`. Modelo e esforço ficam em cada tarefa e valem a partir da próxima mensagem.

Os comandos de barra do terminal (`/tools`, `/usage`, `/model`, `/compact`, `/memory`, `/plugins`, `/watch` e os outros) aparecem na paleta `/` com a lista que o próprio `<name>` manda, junto com as skills e o `!comando` de shell. Dentro de uma tarefa, o comando roda na sessão dela; no campo do quadro, roda num console só do quadro, aberto num painel à direita ("Open console" na paleta o reabre). Escolhas, formulários, abas e controles que o terminal mostraria viram cartões no lugar das perguntas: os números escolhem, Esc fecha sem resposta. Isso precisa do `<name>` com o protocolo de console em `--input-format jsonl`.

| Coluna | O que acontece |
|---|---|
| Backlog | Tarefas do Jira (botão de sincronizar) e as que você descreve no campo do quadro. |
| Planning | Modo Plan: o agente explora o código e apresenta o plano. Se algo só você pode decidir, ele pergunta no próprio cartão. Você aceita, pede outra rodada ou diz o que mudar. |
| Working | Modo Accept edits: o agente edita sem perguntar, mas cada comando que não só lê pede aprovação; roda os testes e faz commits, e ao terminar o quadro envia as branches e abre os pull requests. |
| Review | Modo Manual: nada muda sem a sua aprovação. O Jira recebe um comentário com os links e vai para "In Review" quando a transição existe. |
| Done | O pull request foi mergeado (conferido a cada minuto); o worktree é removido e o Jira vai para "Done". |

Arrastar um cartão do Backlog para Planning começa o plano. No painel do agente, `@` menciona um arquivo do worktree, `/` abre as skills do fluxo e as ações do cartão, e a aba Changes mostra o diff de cada repositório contra a base. O modo não se escolhe: vem da coluna do cartão. As bordas entre a lista de tarefas, o documento e o agente se arrastam como no VS Code (duplo clique volta ao tamanho padrão).

O Jira e o Confluence vêm do conector que o `<name>` já guarda (`/tools add atlassian`, em `~/.<name>/config.json` e `grants.json`; um conector `jira` antigo também serve). O Confluence usa a rota `/wiki` do conector quando ela existe. `JIRA_URL`, `JIRA_USER` e `JIRA_TOKEN` substituem. Variáveis: `BOARD_PORT` (4747), `BOARD_HOST` (127.0.0.1), `BOARD_JQL` (por padrão, o que está aberto e é seu ou sem responsável), `BOARD_DATA` (`~/.<name>/board`, onde ficam os cartões) e `BOARD_PROGRAM` (`<name>`). O `/web` passa ao quadro `PAGE_NAME`, `PAGE_PROGRAM`, `PAGE_HOME` e `PAGE_WORKSPACE` (o nome do programa, o caminho dele, a pasta de configuração e a pasta da sessão); fora dele, o nome vem do `brand.toml`.

No modo Manual, cada edição e cada comando que não só lê abre um cartão de aprovação: Sim; Sim, e permitir todas as edições nesta sessão; Não; ou dizer ao agente o que fazer em vez disso. Perguntas do agente aparecem como opções, com um campo para outra resposta. Em telas estreitas os documentos abrem por cima do agente (botão de expandir) e, abaixo de 700px, a lista de tarefas começa fechada.

Enquanto o plano espera, selecione um trecho dele para comentar: cada comentário marca o trecho com um número e troca o cartão por "Send N comments?", que devolve os comentários ao agente e continua no modo plano. O veredito fica ao lado do plano na conversa ("Approved", ou "Stayed in plan mode" com os comentários).

Antes de cada mensagem o quadro guarda o código do worktree (uma árvore do git, sem commit e sem mexer no índice). Passe o mouse sobre a mensagem e use "Rewind code to here": o cartão mostra quantas linhas e quais arquivos voltam; Rewind restaura esses arquivos e apaga os criados depois. Comandos e o que ficou fora do worktree não voltam, e a conversa continua como estava.

O servidor escuta só em 127.0.0.1 e recusa requisições de outra origem. Num cartão, o modo Auto roda comandos sem perguntar dentro do worktree: use-o só em repositórios em que você confia. Uma pergunta que fica pendente quando o servidor reinicia expira; mande uma mensagem para continuar.

## Desenvolvimento

- `make check` roda `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test`.
- `make hooks` liga os git hooks (`pre-commit`, `commit-msg` com Conventional Commits, `pre-push` que recusa push na `main`).
- `make deliver`, numa worktree, sobe a versão, abre o pull request que se mescla sozinho quando os checks passam, e cria a tag.

As regras do código estão no `CLAUDE.md`.
