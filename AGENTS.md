# beta

Sistema agêntico em Rust que leva uma tarefa da ideia ao pull request no terminal, com uma pessoa aprovando cada passo importante. Contratos em `crates/sdk`, núcleo em `crates/runtime` e `crates/harness`, adaptadores em `channels/cli/crates/ui`, `local`, `browser`, `remote` e `plugin`, comandos de barra em `channels/cli/crates/commands`, o programa em `channels/cli/crates/cli`, o domínio (provedores, agentes, skills, hooks, ferramentas) em `channels/cli/src/` e os provedores como plugins em `channels/cli/plugins/`. Não chama outra aplicação do workspace; fora dele consulta `GET /_edge/tenant_info` (`channels/cli/crates/commands/src/views/connectors/preset.rs`). `ServiceMap` com `repository` igual a `beta` dá as conexões atuais, que mudam com o código.

As regras completas de código, marca e git estão em `CLAUDE.md`.

## Executar

- Compilar: `cargo build`
- Formatar: `cargo fmt --check`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Testes: `cargo test` (alguns usam `node` e `curl` locais; nenhum precisa de rede, banco ou contêiner)
- Tudo junto, como o CI (`.github/workflows/check.yml`): `make check`
- Instalar o binário e os plugins: `make compile`; só os plugins: `make plugins`
- Abrir o programa: `make run`
- Ligar os hooks: `make hooks` (`git config core.hooksPath .githooks`): `pre-commit` roda `make check`, `commit-msg` exige Conventional Commits, `pre-push` exige versão nova em `main`.

## Convenções

- Integra em `origin/main`; um branch por mudança, commits pequenos em Conventional Commits com escopo (`feat(tools)`, `fix(ui)`).
- Entrega com `make deliver` no worktree, tudo commitado: sobe a versão, faz merge `--ff-only` em `main`, cria a tag e faz o push (`scripts/deliver.sh`).
- Testes em arquivo próprio: `foo.rs` declara `#[cfg(test)] mod tests;` e os testes ficam em `foo/tests.rs`; `channels/cli/tests/architecture.rs` impõe isso, arquivos de até 300 linhas, nenhuma crate externa e as camadas.
- Sem `unwrap`, `expect`, `panic!` ou `println!` fora de testes (`[workspace.lints]` em `Cargo.toml`); limites de função em `clippy.toml`.
- O nome do programa vem só de `brand.toml`.

## Outros agentes

- As pastas em `.agents/worktrees/` são worktrees de sessões do beta: outra ferramenta nunca as edita, move ou apaga.
- Um agente de outra ferramenta fala com a sessão de um worktree com `beta mail send --worktree <path> --from <seu nome> "<mensagem>"` e lê a resposta com `beta mail read --as <seu nome> --follow` (`beta mail --help` para o resto).

## Nunca

- Segredos no código ou nos logs.
- Mudar os arquivos de pipeline em `.github/workflows/` (são do DevSecOps).
- Force push, reescrever histórico ou promover entre ambientes.
