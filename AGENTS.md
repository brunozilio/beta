# Núcleo

Núcleo em Rust de um sistema agêntico: só mecanismo, nenhuma política. Contratos em `crates/sdk`, o loop em `crates/runtime`, a sessão e os eventos de hook em `crates/harness`, telemetria em `crates/telemetry`, o envelope em linhas JSON em `crates/wire` (`crates/wire/PROTOCOL.md`), o protocolo de sessão em `crates/serve` (`crates/serve/PROTOCOL.md`), as crates pequenas em `crates/json`, `crates/sys` e `crates/testkit`, as regras em `crates/rules`, o programa `<nome>-engine` em `engine/stdio` (`<nome>` é o nome em `brand.toml`) com os adaptadores de máquina em `engine/machine`, e o SDK em TypeScript em `sdk/typescript/`. Os canais ficam em repositórios próprios e usam o núcleo por tag do git; o de terminal é https://github.com/brunozilio/beta-cli. Não chama outra aplicação; o engine só faz o HTTP que os provedores de um canal pedem. `ServiceMap` com o `repository` deste repositório dá as conexões atuais, que mudam com o código.

As regras completas de código, marca e git estão em `CLAUDE.md`.

## Executar

- Compilar: `cargo build`
- Formatar: `cargo fmt --check`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Testes: `cargo test` (nenhum precisa de rede, banco ou contêiner)
- Tudo junto, como o job `check` do CI (`.github/workflows/check.yml`): `make check`
- SDK em TypeScript, como o job `sdk` (precisa do Node 22): `make sdk-check`
- Engine desta máquina: `make engine`; pacotes do npm em `dist/npm/`: `make npm`
- Ligar os hooks: `make hooks` (`git config core.hooksPath .githooks`): `pre-commit` roda `make check`, `commit-msg` exige Conventional Commits, `pre-push` recusa push para `main`, que só muda por pull request.

## Convenções

- Integra em `origin/main`; um branch por mudança, commits pequenos em Conventional Commits com escopo (`feat(harness)`, `fix(serve)`).
- Entrega com `make deliver` no worktree, tudo commitado: sobe a versão, abre um pull request que entra sozinho quando os checks `check` e `version` passam, depois cria a tag e limpa o worktree (`scripts/deliver.sh`). A tag é o que os canais fixam.
- Mudança num contrato (`sdk`, eventos de hook, wire, protocolo de sessão) que um canal não compila ou não fala sem mudar é breaking: `!` no tipo ou rodapé `BREAKING CHANGE:`.
- Testes em arquivo próprio: `foo.rs` declara `#[cfg(test)] mod tests;` e os testes ficam em `foo/tests.rs`; `crates/rules/tests/architecture.rs` impõe isso, arquivos de até 300 linhas, nenhuma crate externa, as camadas, nenhum acesso à máquina no núcleo e nenhum `unsafe`.
- Sem `unwrap`, `expect`, `panic!` ou `println!` fora de testes (`[workspace.lints]` em `Cargo.toml`); limites de função em `clippy.toml`.
- O nome vem só de `brand.toml`, lido pela variável `BRAND_TOML` de `.cargo/config.toml`.

## Nunca

- Política no núcleo: um texto para o modelo, um limite, um guardrail ou uma ferramenta pertencem a um canal; o que um canal precisa mudar vira um evento de hook.
- Segredos no código ou nos logs.
- Mudar os arquivos de pipeline em `.github/workflows/` (são do DevSecOps).
- Force push, reescrever histórico ou promover entre ambientes.
