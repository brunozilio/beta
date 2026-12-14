# beta-cli

Canal de terminal do beta, em Rust: o programa `beta`, que leva uma tarefa da ideia ao pull request no terminal, com uma pessoa aprovando cada passo importante. O núcleo (contratos `sdk`, `runtime`, `harness`, `telemetry`, `wire`, `json`, `sys`, `testkit`, `rules`) vem de https://github.com/brunozilio/beta por tag do git, a mesma para todas as crates no `Cargo.toml` da raiz. Aqui ficam os adaptadores em `crates/ui`, `local`, `browser`, `remote` e `plugin`, os textos da interface em `crates/words`, comandos de barra em `crates/commands`, o programa em `crates/cli`, o domínio (provedores, agentes, skills, hooks, ferramentas) em `src/` e os provedores como plugins em `plugins/`. Não chama outra aplicação do workspace; fora dele consulta `GET /_edge/tenant_info` (`crates/commands/src/views/connectors/preset.rs`). `ServiceMap` com `repository` igual a `beta-cli` dá as conexões atuais, que mudam com o código.

As regras completas de código, marca e git estão em `CLAUDE.md`.

## Executar

- Compilar: `cargo build`
- Formatar: `cargo fmt --check`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Testes: `cargo test` (alguns usam `node` e `curl` locais; nenhum precisa de rede, banco ou contêiner)
- Tudo junto, como o CI (`.github/workflows/check.yml`): `make check`
- Instalar o binário e os plugins: `make compile`; só os plugins: `make plugins`
- Abrir o programa: `make run`
- Ligar os hooks: `make hooks` (`git config core.hooksPath .githooks`): `pre-commit` roda `make check`, `commit-msg` exige Conventional Commits, `pre-push` recusa push para `main`, que só muda por pull request.

## Convenções

- Para usar um núcleo mais novo: troque a `tag` de todas as dependências do núcleo no `Cargo.toml` da raiz de uma vez e rode `cargo update`.
- Integra em `origin/main`; um branch por mudança, commits pequenos em Conventional Commits com escopo (`feat(tools)`, `fix(ui)`).
- Entrega com `make deliver` no worktree, tudo commitado: sobe a versão, abre um pull request que entra sozinho quando os checks `check` e `version` passam, depois cria a tag e limpa o worktree (`scripts/deliver.sh`).
- Testes em arquivo próprio: `foo.rs` declara `#[cfg(test)] mod tests;` e os testes ficam em `foo/tests.rs`; `tests/architecture.rs` impõe isso, arquivos de até 300 linhas, nenhuma crate externa (só caminhos do workspace ou crates do núcleo por tag) e as camadas; `tests/words.rs` exige cada texto da interface em todas as línguas.
- Sem `unwrap`, `expect`, `panic!` ou `println!` fora de testes (`[workspace.lints]` em `Cargo.toml`); limites de função em `clippy.toml`.
- O nome do programa vem só de `brand.toml`.

## Outros agentes

- As pastas em `.agents/worktrees/` são worktrees de sessões do beta: outra ferramenta nunca as edita, move ou apaga.
- Um agente de outra ferramenta fala com a sessão de um worktree com `beta mail send --worktree <path> --from <seu nome> "<mensagem>"` e lê a resposta com `beta mail read --as <seu nome> --follow` (`beta mail --help` para o resto).

## Nunca

- Segredos no código ou nos logs.
- Mudar os arquivos de pipeline em `.github/workflows/` (são do DevSecOps).
- Force push, reescrever histórico ou promover entre ambientes.
