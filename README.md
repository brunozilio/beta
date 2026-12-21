# O núcleo, os workflows e o terminal

**Um sistema agêntico num repositório só: o mecanismo (contratos, loop, sessão), o motor de workflows duráveis, o programa `<nome>-engine`, o SDK em TypeScript e o canal de terminal `<nome>`.** `<nome>` é o nome em `brand.toml`.

Tudo compila junto, num único workspace do cargo, com uma versão, um `make check` e um release.

- **Contratos** (`core/crates/sdk`): provedores, ferramentas, agentes, skills, hooks e as portas que o núcleo usa para chegar à máquina.
- **Mecanismo de agentes** (`core/crates/runtime`, `core/crates/harness`): o loop, a sessão, os subagentes, os eventos de hook e a contabilidade de cada chamada.
- **Workflows duráveis** (o módulo `workflow` de cada crate do núcleo): a definição, o decisor puro, a execução com o seu journal, os hooks e a telemetria de cada passo ([`CLAUDE.md`](CLAUDE.md), Workflows).
- **Telemetria** (`core/crates/telemetry`): spans OTLP no padrão GenAI do OpenTelemetry.
- **Protocolos** (`core/crates/wire`, `core/crates/serve`): o envelope em linhas JSON ([`core/crates/wire/PROTOCOL.md`](core/crates/wire/PROTOCOL.md)), o protocolo de sessão ([`core/crates/serve/PROTOCOL.md`](core/crates/serve/PROTOCOL.md)) e o protocolo de execução de workflows ([`core/crates/serve/WORKFLOWS.md`](core/crates/serve/WORKFLOWS.md)).
- **Engine** (`engine/stdio`, `engine/machine`): o programa `<nome>-engine`, um só para os dois protocolos: `<nome>-engine --stdio` fala o de sessão (agentes) e `<nome>-engine --runs` o de execução (workflows).
- **SDK em TypeScript** (`sdk/typescript/`): `@<nome>/sdk`, um pacote só, com `engine.session(...)` para agentes ([`sdk/typescript/README.md`](sdk/typescript/README.md)) e `engine.worker(...)` para workflows ([`sdk/typescript/WORKFLOWS.md`](sdk/typescript/WORKFLOWS.md)).
- **Provedores de IA** (`core/crates/providers/`): Claude, ChatGPT, GitHub Copilot, Antigravity, Grok, Kiro e as APIs compatíveis com a da OpenAI, dentro do núcleo para qualquer canal em Rust usar.
- **Modelos locais** (`local/`): modelos que rodam na GPU do próprio Mac, sem internet; hoje, a voz e a audição em português, com `/voice` para conversar falando, e um modelo de linguagem servido como o provedor `local` ([`local/README.md`](local/README.md)).
- **Terminal** (`cli/`): o programa `<nome>`, com as instruções para instalar e usar em [`cli/README.md`](cli/README.md). Ele liga as crates do núcleo direto e roda os workflows dentro do próprio processo.

---

# Como compilar e testar

Instale o [Rust](https://rustup.rs) e o `git`; para o SDK e alguns testes do terminal, o Node 22 ou mais novo.

```sh
git clone https://github.com/brunozilio/beta.git
cd beta
make check
```

| Comando | O que faz |
|---|---|
| `make check` | linter, formatação e testes do repositório inteiro: núcleo, engine, terminal, e, com o Node, a página do quadro e o SDK |
| `make compile` | compila e instala o `<nome>` e o `<nome>-engine` em `~/.local/bin` e o SDK no npm local, com `npm link` |
| `make deliver` | entrega a mudança por pull request, a partir de um worktree |

---

# Como usar num canal

Um canal em Rust usa as crates como dependências do git, com a mesma tag para todas:

```toml
sdk = { git = "https://github.com/brunozilio/beta", tag = "v<versão>" }
harness = { git = "https://github.com/brunozilio/beta", tag = "v<versão>" }
```

Um plugin do terminal feito em outro repositório pega do mesmo repositório, com a mesma tag, também as crates de `cli/` (`plugin`, `builtin`, `commands`...). Para passar a uma versão mais nova, troque a tag de todas de uma vez e rode `cargo update`. Cada canal tem o seu próprio `brand.toml`, lido em tempo de compilação pela variável `BRAND_TOML` do seu `.cargo/config.toml`.

Um canal em TypeScript instala o `@<nome>/sdk` e o pacote do engine da sua plataforma, que o release de cada tag anexa como `.tgz`, e roda o engine como processo filho:

```ts
import { createEngine } from "@<nome>/sdk";

const engine = await createEngine({ binary: "/caminho/do/<nome>-engine" });
```

Com esse engine o canal abre sessões de agentes (`engine.session`) e roda workflows duráveis (`engine.worker`). Um workflow inteiro:

```ts
import { FatalError, createEngine, eq, memoryJournal, workflow } from "@<name>/sdk";
import type { Json, StepContext } from "@<name>/sdk";

const short = (ctx: StepContext) => ctx.idempotencyKey.slice(0, 8);
const reserveStock = (_input: Json, ctx: StepContext) => ({ reservation: `res-${short(ctx)}` });
const releaseStock = (reserved: Json) => void console.log("released", reserved);
const chargeCard = (_input: Json, ctx: StepContext) => ({ charge: `ch-${short(ctx)}`, amount: (ctx.state.input as { amount: number }).amount });
const refund = (charged: Json) => void console.log("refunded", charged);
const ship = (_input: Json, ctx: StepContext) => ({ tracking: `track-${ctx.runId}` });

export const order = workflow("order", { version: 1 })
  .step("reserve", reserveStock, { undo: releaseStock })
  .step("charge", chargeCard, { retry: { maxAttempts: 5, initial: "1s", jitter: 0.2 }, undo: refund })
  .waitForSignal("approval", "payment_approved", { timeout: "7d" })
  .branch("approved", [{ when: eq("signals.payment_approved.ok", true), to: "ship" }])
  .step("decline", () => {
    throw new FatalError("the payment was not approved");
  })
  .step("ship", ship);

export async function main(): Promise<void> {
  const engine = await createEngine();
  try {
    const worker = await engine.worker({ workflows: [order], journal: memoryJournal() });
    const { run } = await worker.start("order", { sku: "A1", amount: 120 });
    await worker.signal(run, "payment_approved", { ok: true });
    console.log(await worker.result(run));
  } finally {
    await engine.close();
  }
}
```

`sdk/typescript/example/readme.ts` é esse exemplo, compilado e rodado pelo `npm test` do SDK; `sdk/typescript/example/channel.ts` é um canal de agentes inteiro e `sdk/typescript/example/workflows.ts` um de workflows.
