# Super UI

Um harness de agente pequeno, em Rust e sem crates externos, feito para um workshop. Tem a tela de terminal, o laço do agente, guardrails, hooks, seis provedores de IA (Claude, ChatGPT, GitHub Copilot, Grok, Antigravity e Kiro) e um modelo `mock` que roda tudo sem conta nem rede.

## Uso

```bash
make run      # abre a tela (cargo run --release)
make check    # fmt, clippy com -D warnings e testes
make hooks    # liga os hooks do git
```

Na primeira vez a sessão já abre no modelo `mock`. Na sessão:

- `/demo <nome>` toca um cenário no modelo `mock`: `edit`, `tasks`, `agents`, `question`, `guardrails`. As ferramentas rodam de verdade: `edit` cria `super-demo/notes.md` na pasta atual, depois de pedir aprovação.
- `/login` lista os provedores; `/login <provedor>` faz o login OAuth da sua assinatura (abre o navegador ou mostra um código, conforme o provedor); `/login <provedor> <chave>` conecta com uma chave de API (ou deixe a chave na variável `<PROVEDOR>_API_KEY`, para ela não aparecer na tela).
- `/model` escolhe o modelo, `/effort` o esforço, `/status` e `/context` mostram o estado, `/resume` retoma uma conversa, `/clear` começa outra, `/skills` lista as skills, `/trust` liga o `config.toml` da pasta, `/help` lista tudo.
- `/btw <pergunta>` responde uma pergunta à parte, sem ferramentas e sem entrar na conversa.
- `shift+tab` troca o modo de permissão, `esc` interrompe o turno, `esc esc` com a caixa vazia desfaz a última troca (os arquivos alterados ficam como estão), digitar durante um turno enfileira o prompt, `ctrl+o` ou um clique expande um resultado dobrado.

As conversas e os logins ficam em `~/.super-ui` (ou na pasta de `SUPER_HOME`), criada só para o dono na primeira vez que o programa roda. `/status` mostra os caminhos.

## Configuração

O `config.toml` na raiz da pasta de trabalho guarda o que vale para o projeto: modelo, esforço, ajustes de provedor e hooks. O arquivo deste repositório vem todo comentado, como exemplo.

```toml
model = "claude-subscription:claude-sonnet-5-5"
effort = "medium"

[providers.claude-subscription]
callback_port = "53692"

[[hooks]]
on = "before_tool"
tool = "bash"
command = "./scripts/allow-bash.sh"

[[hooks]]
on = "stop"
agent = "explore"
prompt = "Were the tests run? Answer BLOCK: <why> if not."
```

- O arquivo só passa a valer depois de `/trust`, que mostra o conteúdo e pede confirmação. Um hook roda comandos na sua máquina e um ajuste de provedor decide para onde o seu login é enviado, então um projeto clonado não liga nada sozinho. Se o arquivo mudar, o `/trust` é pedido de novo.
- Logins nunca ficam nele: o `/login` grava em `~/.super-ui/config.json`, fora do repositório. O que você escolhe com `/model` e `/effort` também vai para lá e vale até a próxima abertura, quando o `config.toml` volta a mandar.
- `~/.super-ui/config.json` aceita os mesmos hooks (em `"hooks"`) e ajustes (em `"settings"`) para valerem em qualquer pasta.

## Hooks

Cada hook roda um comando ou um agente num evento (`prompt`, `before_tool`, `after_tool`, `stop`); `tool` restringe a uma ferramenta. O comando recebe na variável `SUPER_HOOK_EVENT` o caminho de um JSON com o evento (`event`, `tool`, `args`, `result`, `prompt` ou `answer`). Um comando que sai com erro bloqueia (a saída vira o motivo); um agente bloqueia quando responde começando com `BLOCK`.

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

As regras e a arquitetura estão em `CLAUDE.md`; a apresentação do workshop, em `slides/index.html`.
