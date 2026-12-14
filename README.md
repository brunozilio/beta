# Fluxo de desenvolvimento do Beta

Plugin do [Beta](https://github.com/brunozilio/beta-cli) com o fluxo de desenvolvimento: as skills que levam uma tarefa da ideia ao pull request, os agentes revisores e de SRE que elas chamam, e os conectores das ferramentas que o fluxo consulta (tracker, wiki, testes, qualidade, segurança, design e observabilidade).

O Beta continua completo sem ele: o agente principal, o modo plano, os agentes de exploração, planejamento, implementação e os revisores de qualidade e de segurança, e as skills genéricas (`commit`, `run-and-check`, `browser-tools`, `consolidate-memory`, `stop-slop`) ficam no programa. Este plugin acrescenta o fluxo do time.

## O que ele oferece

| Tipo | Itens |
|---|---|
| Skills | `task`, `discover`, `story`, `spec`, `scenarios`, `automate`, `implement`, `mutation`, `review`, `deliver`, `cross-specs`, `release`, `validate`, `retro`, `incident`, `init` |
| Agentes | `spec_reviewer` (no modelo de revisão, `/model review <id>`) e `sre` (só lê); os revisores de qualidade e de segurança que o `/review` também chama são do próprio Beta |
| Conectores (`/tools`) | `jira`, `confluence`, `zephyr`, `sonarqube`, `veracode` (com a assinatura HMAC que a API pede), `figma` e `datadog` |
| Vigia (`/watch`) | `datadog-sre`: cada alerta novo do Datadog abre uma investigação com a skill `incident` e o agente `sre` |

Um repositório ou a pessoa que tiver uma skill ou um agente com o mesmo nome em `.agents/` substitui o do plugin. Para adaptar uma etapa, copie o arquivo de `skills/<nome>/SKILL.md` ou `agents/<nome>.md` deste repositório para o `.agents/` do repositório e edite.

## Como instalar

Instale o Beta primeiro (veja o README do [beta-cli](https://github.com/brunozilio/beta-cli)). Depois:

```sh
git clone https://github.com/brunozilio/beta-development-workflow.git
cd beta-development-workflow
make compile
```

O `make compile` compila o plugin e o instala em `~/.beta/plugins/development-workflow/` (o nome vem do `brand.toml`; `PLUGINS` troca a pasta). Ele vale a partir do próximo início do `beta`; `/plugins` mostra o que ele trouxe.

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
| `/init` | Prepara cada repositório para o agente: o `AGENTS.md`, o formatador, o linter, os testes e os git hooks que faltam |
| `/incident` | Investiga um incidente de produção e escreve o bug com a causa provável |
| `/validate` | Roda os cenários em homologação e entrega as evidências ao QA |
| `/release` | Prepara a release |
| `/cross-specs` | Cruza as specs abertas e aponta conflitos |
| `/retro` | Mede a semana e transforma o que deu errado em melhoria |

O Beta nunca faz merge, nunca faz deploy e nunca corrige produção sozinho: essas decisões são sempre de uma pessoa.

## Desenvolvimento

- `make check` roda `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test`.
- `make hooks` liga os git hooks (`pre-commit`, `commit-msg` com Conventional Commits, `pre-push` que recusa push na `main`).
- `make deliver`, numa worktree, sobe a versão, abre o pull request que se mescla sozinho quando os checks passam, e cria a tag.

As regras do código estão no `CLAUDE.md`.
