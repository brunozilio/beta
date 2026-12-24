<p align="center">
  <img src="docs/assets/beta.gif" width="100%" alt="O quadro do beta em uso: tarefas por etapa, busca, uma tarefa entregue e a caixa de entrada">
</p>

<p align="center">
  <a href="#instalação">Instalação</a> · <a href="#como-usar">Como usar</a> · <a href="#recursos">Recursos</a> · <a href="#como-funciona">Como funciona</a> · <a href="#como-compilar-e-testar">Compilar</a>
</p>

# beta

**O agente de IA do seu time, no navegador, com você no controle de cada decisão.** O beta é um servidor: você abre a página, cria uma tarefa no quadro e o agente lê o código, pergunta, planeja, edita e roda os testes. Ele espera a sua aprovação antes do que importa, e o fluxo de desenvolvimento, da ideia ao pull request, vem junto.

Use o modelo que preferir: Claude, ChatGPT, GitHub Copilot, Antigravity, Grok, Kiro ou uma API compatível com a da OpenAI, como OpenRouter, Ollama e LM Studio.

## Instalação

### Em um servidor, para o time

O servidor precisa ser Linux com systemd, como o Ubuntu 24.04. Dentro dele, rode:

```sh
curl -fsSL https://github.com/brunozilio/beta/releases/latest/download/install.sh | sh -s -- install
```

O instalador pergunta o domínio, se você tiver um, e o usuário e a senha do administrador. Depois instala o programa, o Docker e o `gh` e mostra o endereço. Quem já tem o `beta` no computador pode rodar `beta cloud install`. Para atualizar o servidor, use `beta cloud update`.

### No seu computador

No Linux:

```sh
curl -fsSL https://github.com/brunozilio/beta/releases/latest/download/install.sh | sh
beta web
```

No Mac, [compile o código](#como-compilar-e-testar) com `make compile` e rode `beta web`. `beta web stop` fecha o servidor local, e `beta update` atualiza o programa.

O [README do servidor](cli/README.md) explica domínio, portas, login da empresa e os demais comandos.

## Como usar

1. Abra a página, entre e conecte a sua IA em **Contas**.
2. Ainda em **Contas**, conecte as ferramentas do time.
3. Crie uma tarefa, descreva o que precisa e escolha o squad.
4. Aprove o plano, responda às perguntas e revise o resultado na mesma página.

O quadro mostra cada tarefa em sua etapa: Briefing, Plano, Construção, Revisão e Entregue. Uma tarefa também pode pedir um post, um vídeo ou um documento, e o resultado aparece ao lado da conversa. Na conversa, `/` mostra os comandos.

## Recursos

| Recurso | O que você ganha |
|---|---|
| **Quadro e caixa de entrada** | As tarefas por etapa e, num só lugar, o que espera a sua resposta. |
| **Time de agentes** | Um agente principal coordena especialistas que trabalham em paralelo. |
| **Modo plano** | O agente só lê, pergunta e propõe um plano antes de mudar algo. |
| **Ferramentas conectadas** | Jira, Confluence, Figma, SonarQube, Datadog, GitHub, GitLab, AWS, Linear, Sentry, Notion e outros servidores MCP. |
| **[Aplicativos conectados](cli/README.md#aplicativos-conectados-mcp)** | O servidor também é um servidor MCP: de um cliente como o Claude ou o ChatGPT você abre tarefas, aprova planos e cuida do quadro. |
| **[Workers](cli/README.md#trabalhadores)** | Outras máquinas compilam e testam no lugar do servidor. Em cada uma, `beta worker connect <endereço do servidor>`. |
| **Browser** | Com a extensão instalada, o agente confere telas no seu Chrome. |
| **Acesso do time** | Usuário e senha, passkey ou a conta da empresa (OpenID Connect ou SAML), com os papéis `viewer`, `approver`, `operator` e `admin`. |
| **Memória e habilidades** | O agente lembra das suas preferências e segue as skills guardadas no repositório. |
| **[Sandbox](cli/README.md#sandbox)** | Os comandos rodam num contêiner que só enxerga a pasta do projeto; a rede do contêiner vem ligada. `beta server`, usado na instalação em servidor, liga o Docker se o `config.json` não disser outra coisa. Com `beta web`, no seu computador, o sandbox vem desligado e os comandos rodam direto na máquina: para ligar, ponha `"sandbox": "docker"` (ou `"podman"`) no `config.json`. |
| **Vigias, custos e métricas** | `/watch` investiga alertas e eventos, `/status` mostra o custo e `/metrics` soma o uso e as entregas. |

Claude na web, ChatGPT e Gemini só se conectam a um servidor com endereço `https://` público.

## Como funciona

1. **Entender:** lê o pedido, as regras do repositório e a memória.
2. **Investigar:** explora o código e as ferramentas conectadas.
3. **Perguntar:** o que não dá para decidir sozinho vira uma pergunta.
4. **Planejar:** quando a mudança pede, apresenta um plano para aprovação.
5. **Executar:** trabalha num espaço isolado, fora do código principal.
6. **Verificar:** roda os testes antes de dizer que terminou.
7. **Responder:** conta o que fez, o que verificou e o que ficou em aberto.

O agente não faz deploy por conta própria. O merge só acontece sem uma pessoa quando a revisão automática do squad permite (é o padrão, e dá para desligar em Squads), a leitura da mudança dá risco baixo e os checks passam; nos outros casos, quem decide é uma pessoa.

---

# O núcleo, os workflows e o servidor

**Um sistema agêntico num repositório só: o mecanismo (contratos, loop, sessão), o motor de workflows duráveis, o programa `<nome>-engine`, o SDK em TypeScript e o servidor `<nome>`, usado no navegador.** `<nome>` é o nome em `brand.toml`.

Tudo compila junto, num único workspace do cargo, com uma versão, um `make check` e um release.

- **Contratos** (`core/crates/sdk`): provedores, ferramentas, agentes, skills, hooks e as portas que o núcleo usa para chegar à máquina.
- **Mecanismo de agentes** (`core/crates/runtime`, `core/crates/harness`): o loop, a sessão, os subagentes, os eventos de hook e a contabilidade de cada chamada.
- **Workflows duráveis** (o módulo `workflow` de cada crate do núcleo): a definição, o decisor puro, a execução com o seu journal, os hooks e a telemetria de cada passo ([`CLAUDE.md`](CLAUDE.md), Workflows).
- **Telemetria** (`core/crates/telemetry`): spans OTLP no padrão GenAI do OpenTelemetry.
- **Protocolos** (`core/crates/wire`, `core/crates/serve`): o envelope em linhas JSON ([`core/crates/wire/PROTOCOL.md`](core/crates/wire/PROTOCOL.md)), o protocolo de sessão ([`core/crates/serve/PROTOCOL.md`](core/crates/serve/PROTOCOL.md)) e o protocolo de execução de workflows ([`core/crates/serve/WORKFLOWS.md`](core/crates/serve/WORKFLOWS.md)).
- **Engine** (`engine/stdio`, `engine/machine`): o programa `<nome>-engine`, um só para os dois protocolos: `<nome>-engine --stdio` fala o de sessão (agentes) e `<nome>-engine --runs` o de execução (workflows).
- **SDK em TypeScript** (`sdk/typescript/`): `@<nome>/sdk`, um pacote só, com `engine.session(...)` para agentes ([`sdk/typescript/README.md`](sdk/typescript/README.md)) e `engine.worker(...)` para workflows ([`sdk/typescript/WORKFLOWS.md`](sdk/typescript/WORKFLOWS.md)).
- **Provedores de IA** (`core/crates/providers/`): Claude, ChatGPT, GitHub Copilot, Antigravity, Grok, Kiro e as APIs compatíveis com a da OpenAI, dentro do núcleo para qualquer canal em Rust usar.
- **Servidor** (`cli/`): o programa `<nome>`, com a página web e o quadro de tarefas, e as instruções para instalar e usar em [`cli/README.md`](cli/README.md). Ele liga as crates do núcleo direto e roda os workflows dentro do próprio processo.

---

# Como compilar e testar

Instale o [Rust](https://rustup.rs) e o `git`; para o SDK e alguns testes do servidor, o Node 22 ou mais novo.

```sh
git clone https://github.com/brunozilio/beta.git
cd beta
make check
```

| Comando | O que faz |
|---|---|
| `make check` | linter, formatação e testes do repositório inteiro: núcleo, engine, servidor e, com o Node, a página do quadro e o SDK |
| `make compile` | compila e instala o `<nome>` e o `<nome>-engine` em `~/.local/bin` e o SDK no npm local, com `npm link` |
| `make deliver` | entrega a mudança por pull request, a partir de um worktree |

---

# Como usar num canal

Um canal em Rust usa as crates como dependências do git, com a mesma tag para todas:

```toml
sdk = { git = "https://github.com/brunozilio/beta", tag = "v<versão>" }
harness = { git = "https://github.com/brunozilio/beta", tag = "v<versão>" }
```

Um plugin do servidor feito em outro repositório pega do mesmo repositório, com a mesma tag, também as crates de `cli/` (`plugin`, `builtin`, `commands`...). Para passar a uma versão mais nova, troque a tag de todas de uma vez e rode `cargo update`. Cada canal tem o seu próprio `brand.toml`, lido em tempo de compilação pela variável `BRAND_TOML` do seu `.cargo/config.toml`.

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
