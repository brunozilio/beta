<p align="center">
  <img src="docs/assets/beta.gif" width="100%" alt="O quadro do beta em uso: tarefas por etapa, busca, uma tarefa entregue e a caixa de entrada">
</p>

<p align="center">
  <a href="#instalação">Instalação</a> · <a href="#como-usar">Como usar</a> · <a href="#recursos">Recursos</a> · <a href="#como-funciona">Como funciona</a> · <a href="#como-compilar-e-testar">Compilar</a>
</p>

# beta

**O agente de IA no seu terminal, com você no controle de cada decisão.** Ele lê o código, conversa com você, planeja, edita, roda comandos e testes, e espera a sua aprovação antes do que importa. O fluxo de desenvolvimento, da ideia ao pull request, vem junto.

Use o modelo que preferir: Claude, ChatGPT, GitHub Copilot, Antigravity, Grok, Kiro ou uma API compatível com a da OpenAI, como OpenRouter, Ollama e LM Studio.

## Instalação

No computador (macOS com Apple Silicon ou Linux):

```sh
curl -fsSL https://github.com/brunozilio/beta/releases/latest/download/install.sh | sh
```

Para atualizar, rode `beta update`.

Para o time usar pelo navegador, instale em um servidor Linux com systemd. O comando abaixo roda no seu computador ou no próprio servidor:

```sh
beta cloud install
```

O [README do terminal](cli/README.md) explica domínio, portas e os demais comandos do servidor.

## Como usar

Abra a pasta do seu projeto e rode:

```sh
beta
```

Na primeira vez, conecte a sua IA com `/provider` e escolha o modelo com `/model`. Depois, escreva o que você precisa. `/tools` liga o agente aos serviços do time e `/` mostra os comandos.

`beta web` abre o quadro no navegador: descreva uma tarefa, aprove o plano e acompanhe o que o agente faz. Uma tarefa também pode pedir um post, um vídeo ou um documento, e o resultado aparece ao lado da conversa.

## Recursos

| Recurso | O que você ganha |
|---|---|
| **Time de agentes** | Um agente principal coordena especialistas que trabalham em paralelo. |
| **Modo plano** | Com `shift+tab`, o agente só lê, pergunta e propõe um plano antes de mudar algo. |
| **Ferramentas conectadas** | Jira, Confluence, Figma, SonarQube, Datadog, GitHub, AWS, Linear, Sentry, Notion e servidores MCP. |
| **Browser** | Com `/browser`, o agente confere telas no seu Chrome. |
| **Segundo plano** | Feche o terminal e o agente continua; `beta --resume <id>` volta à sessão. |
| **Controle remoto** | Com `/remote-control`, você conduz as sessões pelo celular. |
| **Memória e habilidades** | Ele lembra das suas preferências e aprende o jeito do time com skills guardadas no repositório. |
| **Sandbox** | Opcional no computador, onde vem desligado: com `"sandbox": "docker"` (ou `"podman"`) no `config.json`, os comandos rodam num contêiner que só enxerga a pasta do projeto. [Mais detalhes](cli/README.md#sandbox). |
| **Custos e métricas** | `/status` mostra o custo da conversa; `/metrics`, o uso, as tarefas e as entregas. |

## Como funciona

1. **Entender:** lê o pedido, as regras do repositório e a memória.
2. **Investigar:** explora o código e as ferramentas conectadas.
3. **Perguntar:** o que não dá para decidir sozinho vira uma pergunta.
4. **Planejar:** quando a mudança pede, apresenta um plano para aprovação.
5. **Executar:** trabalha num espaço isolado, fora do código principal.
6. **Verificar:** roda os testes antes de dizer que terminou.
7. **Responder:** conta o que fez, o que verificou e o que ficou em aberto.

---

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
