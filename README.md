# Beta: o núcleo

**O mecanismo de um sistema agêntico, sem política e sem interface: os contratos, o loop, a sessão, o programa `beta-engine` e o SDK em TypeScript.**

Este repositório não é um programa para usar no dia a dia. É a base sobre a qual cada canal é construído: o terminal, um app de desktop, um celular, um servidor. O núcleo conduz a conversa com o modelo, roda as ferramentas, julga cada chamada pelos hooks, conta o custo de cada chamada e exporta a telemetria; tudo o mais (ferramentas, agentes, skills, provedores, onde a conversa fica guardada, o que aparece na tela) é do canal.

- **Contratos** (`crates/sdk`): provedores, ferramentas, agentes, skills, hooks e as portas que o núcleo usa para chegar à máquina.
- **Mecanismo** (`crates/runtime`, `crates/harness`): o loop, a sessão, os subagentes, os eventos de hook e a contabilidade de cada chamada.
- **Telemetria** (`crates/telemetry`): spans OTLP no padrão GenAI do OpenTelemetry.
- **Protocolos** (`crates/wire`, `crates/serve`): o envelope em linhas JSON ([`crates/wire/PROTOCOL.md`](crates/wire/PROTOCOL.md)) e o protocolo de sessão que o engine fala ([`crates/serve/PROTOCOL.md`](crates/serve/PROTOCOL.md)).
- **Engine** (`engine/stdio`, `engine/machine`): o programa `beta-engine`, que roda o núcleo para um canal escrito em outra linguagem.
- **SDK em TypeScript** (`sdk/typescript/`): o lado de um canal em TypeScript, `@beta/sdk` ([`sdk/typescript/README.md`](sdk/typescript/README.md)).

O programa `beta`, o canal de terminal, fica em https://github.com/brunozilio/beta-cli, com as instruções para instalar e usar.

---

# Como compilar e testar

Instale o [Rust](https://rustup.rs) e o `git`; para o SDK, o Node 22 ou mais novo.

```sh
git clone https://github.com/brunozilio/beta.git
cd beta
make check
```

| Comando | O que faz |
|---|---|
| `make check` | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` |
| `make sdk-check` | compila o `beta-engine` e roda o build e os testes do SDK em `sdk/typescript/` |
| `make engine` | compila o `beta-engine` desta máquina em `dist/engine/<plataforma>/`; `make engine-linux` e `make engine-<plataforma>` para as outras |
| `make npm` | compila o engine e o SDK e monta os pacotes do npm em `dist/npm/` |
| `make hooks` | liga os hooks do git |
| `make deliver` | entrega a mudança por pull request, a partir de um worktree |

---

# Como usar num canal

Um canal em Rust usa as crates do núcleo como dependências do git, com a mesma tag para todas:

```toml
sdk = { git = "https://github.com/brunozilio/beta", tag = "v<versão>" }
harness = { git = "https://github.com/brunozilio/beta", tag = "v<versão>" }
```

Para passar a um núcleo mais novo, troque a tag de todas de uma vez e rode `cargo update`. Cada canal tem o seu próprio `brand.toml`, lido em tempo de compilação pela variável `BRAND_TOML` do seu `.cargo/config.toml`.

Um canal em TypeScript instala o `@beta/sdk` e o pacote do engine da sua plataforma, que o release de cada tag anexa como `.tgz`, e roda o engine como processo filho:

```ts
import { createEngine } from "@beta/sdk";

const engine = await createEngine({ transport: { kind: "stdio", binary: "/caminho/do/beta-engine" } });
```

O resto (agentes, ferramentas, hooks e provedores) está em [`sdk/typescript/README.md`](sdk/typescript/README.md), e `sdk/typescript/example/channel.ts` é um canal inteiro.
