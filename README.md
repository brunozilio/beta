# Super UI

A interface de terminal do Super, em Rust e sem crates externos, rodando com dados mockados: nenhum modelo é chamado e nenhum arquivo é escrito.

## Uso

```bash
make run      # abre a tela (cargo run --release)
make check    # fmt, clippy com -D warnings e testes
```

Na sessão:

- Um prompt qualquer toca o próximo cenário da fila; um prompt que cita o nome de um cenário toca esse cenário.
- `/demo [nome]` escolhe o cenário: `chat`, `edit`, `tasks`, `agents`, `question`, `failure`.
- `/model`, `/effort`, `/status`, `/context`, `/resume`, `/clear`, `/help`, `/exit`.
- `shift+tab` troca o modo (accept edits e bypass dispensam as aprovações), `esc` interrompe o turno, digitar durante um turno enfileira o prompt, `/btw <pergunta>` responde à parte, `ctrl+o` ou um clique expande um resultado dobrado.

## Estrutura

- `crates/ui`: a tela (cópia do Super), com `json`, `encoding`, `sys` e `presence`, de que ela depende.
- `src/script.rs`: os cenários (pensamento, texto, chamadas de ferramenta, diffs, tarefas, subagentes, perguntas, observer).
- `src/data.rs`: modelos, comandos, arquivos e sessões de mentira.
- `src/play.rs`: toca um cenário na tela, com aprovações e interrupção.
- `src/app.rs` e `src/commands.rs`: o laço da sessão e os comandos.
