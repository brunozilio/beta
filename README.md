# Beta

Um harness de agente pequeno, em Rust e sem crates externos, feito para um workshop. Tem a tela de terminal, o laço do agente, guardrails, hooks, seis provedores de IA (Claude, ChatGPT, GitHub Copilot, Grok, Antigravity e Kiro).

## Uso

- `make run` abre a tela (`cargo run --release`).
- `make check` roda fmt, clippy com `-D warnings` e os testes.
- `make hooks` liga os hooks do git.

Na primeira vez a sessão abre sem modelo: conecte um provedor com `/login` e escolha o modelo com `/model`. Na sessão:

- `/login` abre a lista de provedores para escolher; `/login <provedor>` faz o login OAuth da sua assinatura (abre o navegador ou mostra um código, conforme o provedor); `/login <provedor> key` pede uma chave de API num campo que não mostra o que é digitado (ou deixe a chave na variável `<PROVEDOR>_API_KEY`). Uma chave digitada direto no comando é recusada, para não ficar na tela.
- `/model` escolhe o modelo, `/effort` o esforço, `/status` e `/context` mostram o estado, `/resume` retoma uma conversa, `/clear` começa outra, `/skills` lista as skills, `/help` lista tudo.
- `/btw <pergunta>` responde uma pergunta à parte, sem ferramentas e sem entrar na conversa.
- `shift+tab` troca o modo de permissão, `esc` interrompe o turno, `esc esc` com a caixa vazia desfaz a última troca (os arquivos alterados ficam como estão), digitar durante um turno enfileira o prompt, `ctrl+o` ou um clique expande um resultado dobrado.

As configurações, os logins e as conversas ficam em `~/.beta` (ou na pasta de `BETA_HOME`), criada só para o dono na primeira vez que o programa roda. `/status` mostra o caminho do `config.json`.

## Fluxo de uma tarefa

Quatro skills levam uma tarefa da intenção ao pull request. Cada uma é um comando na sessão:

| Comando | O que faz | Onde o humano entra |
|---|---|---|
| `/spec` | Escreve a spec da mudança em `specs/changes/<id da tarefa>.md`: intenção, critérios de aceite, contrato entre serviços, serviços e ordem de merge, cenários de teste, o que a mudança toca, classe de risco e perguntas em aberto | Aprova a spec antes de qualquer código |
| `/implement` | Implementa a spec aprovada na branch com o id da tarefa, com testes e a evidência de cada critério | Só se a spec estiver errada ou incompleta |
| `/review` | Entrega a spec e o diff a três agentes independentes (`spec_reviewer`, `quality_reviewer`, `security_reviewer`), corrige e revisa de novo | Só se os revisores discordarem ou não convergirem |
| `/deliver` | Atualiza a branch, roda os checks, abre o pull request e acompanha a esteira | Revisa e faz o merge: o agente nunca faz |

Cada tarefa roda no seu worktree, em `.beta/worktrees/<id da tarefa>` dentro do repositório, na branch com o id da tarefa. Em um checkout git o guardrail `worktree` recusa qualquer edição fora de um worktree, em todos os modos de permissão: o checkout principal nunca é alterado. Vale também para comandos: o `bash` recebe a pasta em `folder`, e no checkout principal só roda um `git worktree`, `fetch`, `status`, `log`, `diff`, `show`, `rev-parse` ou `remote` simples. Abrir o `beta` numa pasta com vários repositórios protege cada um deles.

O `/spec` lê a tarefa direto do Jira quando as variáveis `JIRA_URL` e `JIRA_TOKEN` estão no ambiente (com `JIRA_USER` também, usa usuário e token; sem ela, o token vai como Bearer). O token nunca aparece na conversa: o comando leva o nome da variável. Sem as variáveis, ele pede para você colar a tarefa. É um atalho provisório, até existir a porta de conector.

A spec da mudança termina no merge: o que permanece vai para a descrição viva do serviço, em `specs/<serviço>.md`.

## Configuração dos provedores

O [config.toml](config.toml) na raiz guarda os valores de que cada provedor parte: client id do OAuth, endereços, portas, versões e escopos, uma tabela por provedor. Ele é embutido no programa na compilação, então mudar um valor ali vale a partir do próximo `make run`.

Para trocar um valor só na sua máquina, sem recompilar, use `"settings"` no `~/.beta/config.json`:

```json
{ "settings": { "grok": { "api": "https://example.test/v1" } } }
```

## Hooks

Em `~/.beta/config.json`, cada hook roda um comando ou um agente num evento (`prompt`, `before_tool`, `after_tool`, `stop`):

```json
{
  "hooks": [
    { "on": "before_tool", "tool": "bash", "command": "./scripts/allow-bash.sh" },
    { "on": "stop", "agent": "explore", "prompt": "Were the tests run? Answer BLOCK: <why> if not." }
  ]
}
```

O comando recebe na variável `BETA_HOOK_EVENT` o caminho de um JSON com o evento (`event`, `tool`, `args`, `result`, `prompt` ou `answer`). Um comando que sai com erro bloqueia (a saída vira o motivo); um agente bloqueia quando responde começando com `BLOCK`. Os hooks ficam só no arquivo do usuário, nunca no repositório, para um projeto clonado não executar comandos por conta própria.

## Estrutura

| Onde | O que é |
|---|---|
| `crates/json`, `encoding`, `sys` | Folhas: JSON, base64/SHA-256, ANSI e diff |
| `crates/sdk` | Os contratos: `Provider`, `Tool`, `Agent`, `Skill`, `Mode`, `Guardrail`, `Front` e as portas |
| `crates/runtime` | O laço do agente: chama o modelo, lê o stream, roda as ferramentas |
| `crates/guardrails` | O portão e os guardrails |
| `crates/toml` | Leitor do subconjunto de TOML usado no `config.toml` |
| `crates/harness` | A sessão: configuração, histórico, hooks, subagentes, skills |
| `crates/llm` | Os provedores de IA |
| `crates/local` | As portas nesta máquina: disco, shell, HTTP (curl), navegador e o retorno do login |
| `crates/ui` | A tela do terminal |
| `crates/testkit` | Dublês de teste compartilhados |
| `src/tools`, `agents`, `skills`, `modes` | O que vem de fábrica: um arquivo por item e uma linha no `mod.rs` |
| `src/app.rs`, `commands.rs`, `screen.rs` | A montagem: liga tudo, os comandos e a tela como `Front` |
| `src/mock.rs` | Só nos testes: um modelo roteirizado que exercita a montagem sem conta nem rede |

As regras e a arquitetura estão em `CLAUDE.md`.
