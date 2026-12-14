import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { test } from "node:test";
import { createEngine, createProvider, defineAgent, defineHook, defineTool } from "../src/index";
import type { Config, Engine, Json, Message, ProviderDefinition, SessionEvent, StreamEvent } from "../src/types";

const program = process.env.BETA_BINARY ?? join(__dirname, "..", "..", "..", "..", "target", "debug", "program");

interface Scripted {
  url: string;
  bodies: string[];
  answer(lines: Json[]): void;
  close(): void;
}

async function scripted(): Promise<Scripted> {
  const answers: string[] = [];
  const bodies: string[] = [];
  const server = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => (body += new TextDecoder().decode(chunk)));
    request.on("end", () => {
      bodies.push(body);
      response.writeHead(200, { "content-type": "application/x-ndjson" });
      response.end(answers.shift() ?? '{"text":"no answer was scripted"}\n{"done":true}\n');
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  const address = server.address();
  const port = typeof address === "object" && address !== null ? address.port : 0;
  return {
    url: `http://127.0.0.1:${port}`,
    bodies,
    answer: (lines) => answers.push(lines.map((line) => `${JSON.stringify(line)}\n`).join("")),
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

function script(url: string): ProviderDefinition {
  return {
    info: { id: "script", name: "Script", label: "Scripted answers", access: "key", rank: 0, window: 100_000, framing: "ndjson" },
    settings: [["max_output_tokens", "1000"]],
    base: () => url,
    headers: (_ctx, config) => [["authorization", config.api_key]],
    encode: async (_ctx, config, turn) => ({
      call: {
        url: `${url}/turn`,
        headers: [["authorization", config.api_key], ["content-type", "application/json"]],
        body: JSON.stringify({ model: turn.model, messages: turn.messages.length, tools: turn.tools.map((tool) => tool.name) }),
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

const key: Config = { api_key: "sk-script", base_url: "", method: "key", auth: null };

function assembled(url: string) {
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

async function started(t: { skip(message?: string): void }): Promise<Engine | null> {
  if (!existsSync(program)) {
    t.skip(`build the engine first (cargo build -p cli --bin program) or set BETA_BINARY; ${program} is missing`);
    return null;
  }
  return createEngine({ transport: { kind: "stdio", binary: program, home: join(__dirname, "home") } });
}

test("a turn runs the tool through the hook, streams its events, saves its messages and resumes", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    assert.equal(engine.welcome.protocol, 1);
    const world = assembled(server.url);
    server.answer([{ call: "note", id: "c1", input: { path: "todo.md" } }, { done: true }]);
    server.answer([{ text: "noted it" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: world.agent, hooks: world.hooks });
    const events: SessionEvent[] = [];
    const turn = session.send("note the plan");
    for await (const event of turn) events.push(event);
    const outcome = await turn;
    assert.equal(outcome.ended, "done", outcome.text);
    assert.equal(outcome.text, "noted it");
    const kinds = events.map((event) => event.type);
    assert.equal(kinds[0], "turn_start");
    assert.equal(kinds[kinds.length - 1], "turn_end");
    const call = events.find((event) => event.type === "tool_call");
    assert.equal(call?.type === "tool_call" ? call.name : "", "note");
    const result = events.find((event) => event.type === "tool_result");
    assert.ok(result?.type === "tool_result" && result.ok && result.text.startsWith("noted todo.md"), JSON.stringify(result));
    assert.deepEqual(world.ran, [{ path: "todo.md" }]);
    assert.deepEqual(world.attempts, ["note"]);
    assert.equal(session.metadata.allowed, "note");
    assert.equal(world.saved.length, 4);
    assert.deepEqual(session.messages(), world.saved);
    assert.ok(server.bodies[0].includes("\"tools\":[\"note\""), server.bodies[0]);
    assert.ok(session.spend().total.calls >= 2);
    await session.close();

    server.answer([{ text: "again" }, { done: true }]);
    const later = assembled(server.url);
    const resumed = await engine.session({
      id: session.id,
      root: "/work",
      agent: later.agent,
      hooks: later.hooks,
      resume: { messages: world.saved, metadata: session.metadata },
    });
    assert.equal(resumed.messages().length, 4);
    assert.equal(resumed.metadata.allowed, "note");
    const again = await resumed.send("and again");
    assert.equal(again.text, "again");
    assert.ok(server.bodies[2].includes("\"messages\":5"), server.bodies[2]);
    assert.equal(resumed.messages().length, 6);
    await resumed.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("a call no hook allows is asked of the person, and a no keeps it from running", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    server.answer([{ call: "note", id: "c1", input: { path: "a" } }, { done: true }]);
    server.answer([{ text: "fine" }, { done: true }]);
    const asked: string[] = [];
    const session = await engine.session({
      root: "/work",
      agent: world.agent,
      handlers: {
        approve: async (request) => {
          asked.push(request.tool);
          return "no";
        },
      },
    });
    const outcome = await session.send("note it");
    assert.equal(outcome.ended, "done");
    assert.deepEqual(asked, ["note"]);
    assert.deepEqual(world.ran, []);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});
