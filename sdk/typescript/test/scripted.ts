import { existsSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { VARIABLE } from "../src/brand";
import { createEngine, createProvider, defineAgent, defineHook, defineTool } from "../src/index";
import type { Config, Engine, Json, Message, ProviderDefinition, StreamEvent, Telemetry } from "../src/types";

const program = process.env[`${VARIABLE}_BINARY`] ?? join(__dirname, "..", "..", "..", "..", "target", "debug", "engine");

export interface Scripted {
  url: string;
  bodies: string[];
  answer(lines: Json[], status?: number): void;
  close(): void;
}

export async function scripted(): Promise<Scripted> {
  const answers: { status: number; body: string }[] = [];
  const bodies: string[] = [];
  const server = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => (body += new TextDecoder().decode(chunk)));
    request.on("end", () => {
      bodies.push(body);
      const next = answers.shift() ?? { status: 200, body: '{"text":"no answer was scripted"}\n{"done":true}\n' };
      response.writeHead(next.status, { "content-type": "application/x-ndjson" });
      response.end(next.body);
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  const address = server.address();
  const port = typeof address === "object" && address !== null ? address.port : 0;
  return {
    url: `http://127.0.0.1:${port}`,
    bodies,
    answer: (lines, status = 200) => answers.push({ status, body: lines.map((line) => `${JSON.stringify(line)}\n`).join("") }),
    close: () => server.close(),
  };
}

function replayed(frame: Json): StreamEvent[] {
  const line = (frame ?? {}) as { text?: string; call?: string; id?: string; input?: Json; done?: boolean };
  if (line.text !== undefined) return [{ type: "text", text: line.text }];
  if (line.call !== undefined) {
    return [
      { type: "block", block: { type: "tool_use", id: line.id ?? "call-1", name: line.call, input: line.input ?? {} } },
      { type: "stop", reason: "tool_use" },
    ];
  }
  return [{ type: "usage", usage: { input: 12, output: 3, cache_read: null, cache_write: null, searches: null, credits: null } }, { type: "done" }];
}

export function script(url: string): ProviderDefinition {
  return {
    info: { id: "script", name: "Script", label: "Scripted answers", access: "key", rank: 0, window: 100_000, framing: "ndjson" },
    settings: [["max_output_tokens", "1000"]],
    base: () => url,
    headers: (_ctx, config) => [["authorization", config.api_key]],
    encode: async (_ctx, config, turn) => ({
      call: {
        url: `${url}/turn`,
        headers: [["authorization", config.api_key], ["content-type", "application/json"]],
        body: JSON.stringify({
          model: turn.model,
          messages: turn.messages.length,
          tools: turn.tools.map((tool) => tool.name),
          agent: turn.tools.find((tool) => tool.name === "Agent") ?? null,
          system: turn.system,
          said: turn.messages.flatMap((message) =>
            message.blocks.flatMap((block) => (block.type === "text" ? [block.text] : block.type === "tool_result" ? [block.content] : [])),
          ),
        }),
      },
      state: {},
    }),
    frame: (_state, frame) => (frame.kind === "json" ? replayed(frame.value) : []),
    classify: (status, body) => ({ kind: "provider", message: `the script answered ${status}: ${body}`, retry_after_ms: null }),
    catalog: async () => [
      {
        id: "script:m1",
        label: "m1",
        provider: "script",
        window: 100_000,
        capabilities: {
          reasoning: false,
          adaptive_thinking: false,
          max_output_tokens: 1000,
          auto_compact_token_limit: null,
          reasoning_levels: [],
          endpoints: [],
          complete: true,
        },
      },
    ],
  };
}

export const key: Config = { api_key: "sk-script", base_url: "", method: "key", auth: null };

export function assembled(url: string) {
  const provider = createProvider(script(url), { credentials: { get: async () => key, put: async () => undefined } });
  const ran: Json[] = [];
  const attempts: string[] = [];
  const saved: Message[] = [];
  const note = defineTool<{ path: string }>({
    name: "note",
    description: "Writes a note at a path.",
    schema: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
    async run(ctx, args) {
      ran.push(args);
      return `noted ${args.path} after ${ctx.messages().length} messages`;
    },
  });
  const guard = defineHook({
    name: "guard",
    event: "PreToolUse",
    run(ctx, { attempt }) {
      attempts.push(attempt.tool);
      ctx.session.metadata.allowed = attempt.tool;
      return attempt.tool === "note" ? { allow: true } : { block: "only notes" };
    },
  });
  const keep = defineHook({
    name: "keep",
    event: "MessagesAppended",
    run: (_ctx, { messages }) => void saved.push(...messages),
  });
  const agent = defineAgent({
    name: "main",
    description: "Takes notes",
    instructions: "You take notes.",
    model: provider("m1", { effort: "low" }),
    tools: [note],
  });
  return { agent, hooks: [guard, keep], ran, attempts, saved };
}

export async function started(t: { skip(message?: string): void }, telemetry?: Telemetry): Promise<Engine | null> {
  if (!existsSync(program)) {
    t.skip(`build the engine first (cargo build -p stdio --bin engine) or set ${VARIABLE}_BINARY; ${program} is missing`);
    return null;
  }
  return createEngine({ transport: { kind: "stdio", binary: program, home: join(__dirname, "home") }, telemetry });
}
