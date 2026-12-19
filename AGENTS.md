# Núcleo, workflows e terminal

Um sistema agêntico em Rust, num repositório e num workspace só. O núcleo é só mecanismo, nenhuma política: contratos em `core/crates/sdk`, o loop em `core/crates/runtime`, a sessão e os eventos de hook em `core/crates/harness`, telemetria em `core/crates/telemetry`, o envelope em linhas JSON em `core/crates/wire` (`core/crates/wire/PROTOCOL.md`), o protocolo de sessão em `core/crates/serve` (`core/crates/serve/PROTOCOL.md`), as crates pequenas em `core/crates/json`, `core/crates/sys` e `core/crates/testkit` e as regras em `core/crates/rules`. O motor de workflows duráveis fica em `flow/crates/` (definição, decisor, execução, telemetria e o protocolo de execução, `flow/crates/serve/PROTOCOL.md`; regras e arquitetura em `flow/CLAUDE.md`). O programa `<nome>-engine` em `engine/stdio` (`<nome>` é o nome em `brand.toml`) fala os dois protocolos, `--stdio` o de sessão e `--runs` o de execução, com os adaptadores de máquina em `engine/machine`; o SDK em TypeScript, um pacote para os dois, em `sdk/typescript/`. O canal de terminal, o programa `<nome>`, fica em `cli/` (adaptadores, comandos, domínio e plugins; regras e arquitetura em `cli/CLAUDE.md`, resumo em `cli/AGENTS.md`). Os plugins de provedores ficam em repositórios próprios e usam as crates daqui por tag do git. Não chama outra aplicação; o engine só faz o HTTP que os provedores de um canal pedem. `ServiceMap` com o `repository` deste repositório dá as conexões atuais, que mudam com o código.

As regras completas de código, marca e git estão em `CLAUDE.md`.

## Executar

- Compilar: `cargo build`
- Formatar: `cargo fmt --check`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Testes: `cargo test` (alguns do terminal usam `node` e `curl` locais; nenhum precisa de rede, banco ou contêiner)
- Tudo junto, como o job `check` do CI (`.github/workflows/check.yml`): `make check`
- SDK em TypeScript, como o job `sdk` (precisa do Node 22): `make sdk-check`
- Engine desta máquina: `make engine`; pacotes do npm em `dist/npm/`: `make npm`
- Instalar o `<nome>`, os plugins e o `<nome>-engine`: `make compile`; abrir o terminal: `make run`; registrar o SDK com `npm link`: `make sdk`
- Ligar os hooks: `make hooks` (`git config core.hooksPath .githooks`): `pre-commit` roda `make check`, `commit-msg` exige Conventional Commits, `pre-push` recusa push para `main`, que só muda por pull request.

## Convenções

- Integra em `origin/main`; um branch por mudança, commits pequenos em Conventional Commits com escopo (`feat(harness)`, `fix(serve)`).
- Entrega com `make deliver` no worktree, tudo commitado: sobe a versão, abre um pull request que entra sozinho quando os checks `check` e `version` passam, depois cria a tag e limpa o worktree (`scripts/deliver.sh`). A tag é o que os canais fixam.
- Mudança num contrato (`sdk`, eventos de hook, wire, protocolo de sessão ou de execução) que um canal não compila ou não fala sem mudar é breaking: `!` no tipo ou rodapé `BREAKING CHANGE:`.
- Testes em arquivo próprio: `foo.rs` declara `#[cfg(test)] mod tests;` e os testes ficam em `foo/tests.rs`; `core/crates/rules/tests/architecture.rs` impõe isso, arquivos de até 300 linhas, nenhuma crate externa no núcleo, as camadas, nenhum acesso à máquina no núcleo e nenhum `unsafe`; `cli/tests/architecture.rs` impõe as do terminal e a lista fechada de pacotes externos do `Cargo.lock`.
- Sem `unwrap`, `expect`, `panic!` ou `println!` fora de testes (`[workspace.lints]` em `Cargo.toml`); limites de função em `clippy.toml`.
- O nome vem só de `brand.toml`, lido pela variável `BRAND_TOML` de `.cargo/config.toml`.

## Nunca

- Política no núcleo: um texto para o modelo, um limite, um guardrail ou uma ferramenta pertencem a um canal; o que um canal precisa mudar vira um evento de hook.
- Segredos no código ou nos logs.
- Mudar os arquivos de pipeline em `.github/workflows/` (são do DevSecOps).
- Force push, reescrever histórico ou promover entre ambientes.
