# beta desktop

O beta numa janela, para macOS e Linux, feito com [GPUI](https://gpui.rs). As sessões são as mesmas da CLI: mesmo motor, mesmas ferramentas, skills, agentes, hooks, guardrails e configuração em `~/.beta`. O que muda é a tela.

## Rodar

```sh
make desktop-run          # abre a janela no workspace atual
make desktop              # só compila (release)
make desktop-bundle       # macOS: dist/beta.app assinado ad hoc
make desktop-check        # fmt, clippy e testes de desktop/
make desktop-linux        # compila e testa no Linux, num contêiner Docker
```

O app recebe a pasta do workspace como primeiro argumento (`beta-desktop ~/code/meu-workspace`) e, sem argumento, usa a pasta atual.

No Linux, o GPUI precisa de `libxkbcommon`, `libxkbcommon-x11`, `libwayland`, `libvulkan`, `libx11-xcb`, `libxcb`, `fontconfig` e `freetype`, e funciona em X11 e Wayland.

## A tela

- **Barra lateral:** repositórios do workspace e seus worktrees. Um clique abre a sessão daquele worktree. O `⎇` fica roxo quando o agente está trabalhando e um número amarelo conta as decisões pendentes. Em **Aprovações** ficam as decisões de todas as sessões abertas.
- **Sessão:** a transcrição da CLI com `⏺`, `✻` e `❯`. Cada chamada de ferramenta ocupa uma linha (`Edit(src/x.rs) +12 −3 ✓`) e abre com um clique. Os subagentes aparecem ao vivo.
- **Editor:** `⏎` envia, `⇧⏎` quebra a linha, `←`/`→` (com `⌥` por palavra), `⌘←`/`⌘→` e `↑`/`↓` no histórico; `esc` interrompe o agente. `/` no início sugere os comandos e `@` sugere os arquivos do worktree (`⇥` ou `⏎` completa). `⌘V` cola texto, arquivos (como `@caminho`) e imagens, que vão com a próxima mensagem. O que você envia enquanto o agente trabalha entra na fila (`⏵`). O texto chega pela entrada do sistema, então acentos, teclas mortas, IME, ditado e o seletor de emoji funcionam como em qualquer campo.
- **Seleção:** `⇧` com as setas (e `⌥`, `⌘`) seleciona, `⌘A` seleciona tudo, `⌘C`/`⌘X` copiam e recortam; o mouse posiciona o cursor e arrastar seleciona. Digitar substitui a seleção.
- **Saída ao vivo:** `!comando` e o Bash do agente mostram as últimas linhas da saída enquanto rodam.
- **Linha do fluxo:** quando a sessão carrega as skills do fluxo (story, spec, scenarios, implement, review, deliver, release, validate), o topo mostra `História ✓ ─ Spec ⏸ você ─ …`. A etapa vem do evento `Show::Stage`, que o motor emite a cada skill carregada, e do portão que espera; o argumento da skill (a chave da tarefa no Jira, por exemplo) aparece no fim da linha. A nota DD6/CIRK ainda não: as skills não a informam ao motor.
- **Sessões lado a lado:** `⌘\` abre a sessão anterior ao lado da atual.
- **Telas dos comandos:** `/status`, `/usage`, `/context`, `/config`, `/plugins`, `/memory`, `/metrics` e os outros que no terminal abrem abas viram uma folha sobre a sessão, com uma aba por página (`←`/`→`, `esc` fecha). Campos secretos aparecem como `•`.
- **Painel direito:** Diff do worktree (atualizado a cada ferramenta; `⌘D` alterna entre unificado e lado a lado), Tarefas (`TodoWrite`), Agentes e Uso (custo da sessão e de todas as abertas, com um gráfico de custo por turno).
- **`/resume`:** a conversa retomada volta inteira para a transcrição.
- **Paleta (`⌘K` / `Ctrl+K`):** os comandos de barra da sessão, troca de sessão, tema claro/escuro e interromper.

### Decisões

| O agente pede | Na janela | Teclas |
|---|---|---|
| permissão para uma ferramenta | cartão com a prévia (diff ou comando) | `Y` sim · `A` sempre · `N`/`esc` não |
| `AskUserQuestion` | cartão com abas por pergunta; a opção recomendada vem destacada; o editor vira o campo "Outro" | `1`–`9` escolhe · `⇥` próxima pergunta · `⏎` responde |
| `ExitPlanMode` / `Present` (portão) | leitor em tela cheia, com índice e uma aba por arquivo; clicar num trecho cita o trecho no editor | `⌘⏎` aprova · `⏎` pede a mudança escrita · `esc` fecha |
| confiar numa pasta | cartão antes de abrir a sessão | `⏎`/`Y` confia · `esc`/`N` abre sem |

Quando uma decisão chega numa sessão fora de foco, o sistema mostra uma notificação.

`⌘1`–`⌘9` trocam de sessão, `⌘W` fecha a atual e `⌘V` cola.

## Como é feito

- `core/` (crate `desk`) não depende do GPUI. Ele traz o `DesktopFront`, que implementa `sdk::Front` e `commands::Console` e faz o motor esperar por canais até a pessoa decidir. Traz também a sessão numa thread (`Handle`), a transcrição, a aba (`Tab`) e a leitura de git. Uma tela web futura pode reaproveitar tudo isso, e o GPUI 0.3 já tem um alvo web.
- `app/` só desenha. O tema usa a paleta da CLI (`crates/ui/src/theme/palette.rs`, One Dark e One Light).
- A sessão sobe por `cli::embed::run`, a mesma montagem do terminal sem o terminal.

`desktop/` é um workspace à parte: é o único lugar do beta com crates externas (o GPUI), e a regra de "nenhuma crate externa" de `tests/architecture.rs` continua valendo no resto. Em `vendor/` estão `gpui` e `gpui-macros` 0.3.0 com duas trocas (`mem::DropGuard` e `str::trim_prefix`), porque essas duas APIs ainda são instáveis no nosso toolchain. Quando o toolchain as estabilizar, o `[patch]` sai.

## Ainda não tem

- Pareamento com o celular (`/remote-control`) e a frota em segundo plano continuam só na CLI.
- O clique e o arrasto no editor não foram testados por mim: cliques simulados não chegam ao app nesta máquina. Vale conferir com o mouse.
- A composição de acentos e IME passa pela entrada de texto do sistema, mas só foi testada com teclas simuladas; vale conferir com um teclado de verdade.
