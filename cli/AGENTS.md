# O servidor

O canal de servidor, em Rust: o programa `<name>` (o nome em `brand.toml`), um agente de código usado no navegador, com uma pessoa aprovando cada passo importante. Esta pasta, `cli/`, faz parte do repositório do núcleo: as crates dele (contratos `sdk`, `runtime`, `harness`, `telemetry`, `wire`, `json`, `sys`, `testkit`, `rules`, `serve` e `machine`, com o motor de workflows nos módulos `workflow`) entram por caminho, listadas em `[workspace.dependencies]` do `Cargo.toml` da raiz do repositório. Os caminhos abaixo são relativos a `cli/`; os comandos `make` rodam na raiz do repositório. Aqui ficam os adaptadores em `crates/local`, `browser`, `remote` e `plugin`, os textos da interface em `crates/words`, comandos de barra em `crates/commands`, o programa em `crates/cli`, o domínio (provedores, agentes, skills, hooks, ferramentas) em `src/` e os provedores como plugins em `plugins/`. Não chama outra aplicação do workspace; fora dele consulta `GET /_edge/tenant_info` (`crates/commands/src/views/connectors/preset.rs`).

As regras completas de código, marca e git estão em `CLAUDE.md`. As de cada parte (quadro, servidor, hooks, ferramentas) estão em `docs/`, um arquivo por parte: leia o da parte antes de mudá-la.

## Executar

- Compilar: `cargo build`
- Formatar: `cargo fmt --check`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Testes: `cargo test` (alguns usam `node` e `curl` locais; nenhum precisa de rede, banco ou contêiner)
- Tudo junto: `make check`
- Compilar e instalar o programa, o engine, os plugins, o board e o SDK: `make compile`
- Ligar os hooks: `git config core.hooksPath .githooks`: `pre-commit` roda `make check`, `commit-msg` exige Conventional Commits, `pre-push` recusa push para `main`, que só muda por pull request.

## Convenções

- Integra em `origin/main`; um branch por mudança, commits pequenos em Conventional Commits com escopo (`feat(tools)`, `fix(ui)`).
- Entrega com `make deliver` no worktree, tudo commitado: sobe a versão, abre um pull request que entra sozinho quando os checks `check` e `version` passam, depois cria a tag e limpa o worktree (`scripts/deliver.sh`).
- Testes em arquivo próprio: `foo.rs` declara `#[cfg(test)] mod tests;` e os testes ficam em `foo/tests.rs`; `tests/architecture.rs` impõe isso, arquivos de até 300 linhas, nenhuma crate externa (só caminhos do workspace, fora a lista fechada do `rustix`) e as camadas; `tests/words.rs` exige cada texto da interface em todas as línguas.
- Sem `unwrap`, `expect`, `panic!` ou `println!` fora de testes (`[workspace.lints]` em `Cargo.toml`); limites de função em `clippy.toml`.
- O nome do programa vem só de `brand.toml`.

## Outros agentes

- As pastas em `.agents/worktrees/` são worktrees de sessões do programa: outra ferramenta nunca as edita, move ou apaga.
- Um agente de outra ferramenta fala com a sessão de um worktree com `<name> mail send --worktree <path> --from <seu nome> "<mensagem>"` e lê a resposta com `<name> mail read --as <seu nome> --follow` (`<name> mail --help` para o resto).

## Nunca

- Segredos no código ou nos logs.
- Mudar os arquivos de pipeline em `.github/workflows/` (são do DevSecOps).
- Force push, reescrever histórico ou promover entre ambientes.
