# Super UI

Um harness de agente pequeno, em Rust e sem crates externos, feito para um workshop. Tem a tela de terminal, o laço do agente, guardrails, hooks, seis provedores de IA (Claude, ChatGPT, GitHub Copilot, Grok, Antigravity e Kiro) e um modelo `mock` que roda tudo sem conta nem rede.

## Uso

- `make run` abre a tela (`cargo run --release`).
- `make check` roda fmt, clippy com `-D warnings` e os testes.
- `make hooks` liga os hooks do git.

Na primeira vez a sessão já abre no modelo `mock`. Na sessão:

- `/demo <nome>` toca um cenário no modelo `mock`: `edit`, `tasks`, `agents`, `question`, `guardrails`. As ferramentas rodam de verdade: `edit` cria `super-demo/notes.md` na pasta atual, depois de pedir aprovação.
- `/login` lista os provedores; `/login <provedor>` faz o login OAuth da sua assinatura (abre o navegador ou mostra um código, conforme o provedor); `/login <provedor> key` pede uma chave de API num campo que não mostra o que é digitado (ou deixe a chave na variável `<PROVEDOR>_API_KEY`). Uma chave digitada direto no comando é recusada, para não ficar na tela.
- `/model` escolhe o modelo, `/effort` o esforço, `/status` e `/context` mostram o estado, `/resume` retoma uma conversa, `/clear` começa outra, `/skills` lista as skills, `/help` lista tudo.
- `/btw <pergunta>` responde uma pergunta à parte, sem ferramentas e sem entrar na conversa.
- `shift+tab` troca o modo de permissão, `esc` interrompe o turno, `esc esc` com a caixa vazia desfaz a última troca (os arquivos alterados ficam como estão), digitar durante um turno enfileira o prompt, `ctrl+o` ou um clique expande um resultado dobrado.

As configurações, os logins e as conversas ficam em `~/.super-ui` (ou na pasta de `SUPER_HOME`), criada só para o dono na primeira vez que o programa roda. `/status` mostra o caminho do `config.json`.

## Configuração dos provedores

O [config.toml](config.toml) na raiz guarda os valores de que cada provedor parte: client id do OAuth, endereços, portas, versões e escopos, uma tabela por provedor. Ele é embutido no programa na compilação, então mudar um valor ali vale a partir do próximo `make run`.

Para trocar um valor só na sua máquina, sem recompilar, use `"settings"` no `~/.super-ui/config.json`:

```json
{ "settings": { "grok-subscription": { "api": "https://example.test/v1" } } }
```

## Hooks

Em `~/.super-ui/config.json`, cada hook roda um comando ou um agente num evento (`prompt`, `before_tool`, `after_tool`, `stop`):

```json
{
  "hooks": [
    { "on": "before_tool", "tool": "bash", "command": "./scripts/allow-bash.sh" },
    { "on": "stop", "agent": "explore", "prompt": "Were the tests run? Answer BLOCK: <why> if not." }
  ]
}
```

O comando recebe na variável `SUPER_HOOK_EVENT` o caminho de um JSON com o evento (`event`, `tool`, `args`, `result`, `prompt` ou `answer`). Um comando que sai com erro bloqueia (a saída vira o motivo); um agente bloqueia quando responde começando com `BLOCK`. Os hooks ficam só no arquivo do usuário, nunca no repositório, para um projeto clonado não executar comandos por conta própria.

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
| `src/app.rs`, `commands.rs`, `screen.rs`, `mock.rs` | A montagem: liga tudo, os comandos, a tela como `Front` e o modelo `mock` |

As regras e a arquitetura estão em `CLAUDE.md`.
