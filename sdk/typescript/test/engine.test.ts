import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { createEngine, createProvider, defineAgent, defineHook, defineTool } from "../src/index";
import type { SessionEvent } from "../src/types";
import { assembled, key, script, scripted, started } from "./scripted";

test("a turn runs the tool through the hook, streams its events, saves its messages and resumes", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    assert.equal(engine.welcome.protocol, 2);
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
    assert.ok(server.bodies[0].includes('"tools":["note"'), server.bodies[0]);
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
    assert.ok(server.bodies[2].includes('"messages":5'), server.bodies[2]);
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

test("closing the engine in the middle of a turn cancels the turn instead of waiting for the model", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    let entered: () => void = () => undefined;
    let release: () => void = () => undefined;
    const running = new Promise<void>((resolve) => (entered = resolve));
    const held = new Promise<void>((resolve) => (release = resolve));
    const provider = createProvider(script(server.url), { credentials: { get: async () => key, put: async () => undefined } });
    const slow = defineTool<{ path: string }>({
      name: "note",
      description: "Writes a note at a path.",
      schema: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
      async run() {
        entered();
        await held;
        return "noted";
      },
    });
    const allow = defineHook({ name: "allow", event: "PreToolUse", run: () => ({ allow: true }) });
    const agent = defineAgent({ name: "main", description: "Takes notes", instructions: "You take notes.", model: provider("m1"), tools: [slow] });
    server.answer([{ call: "note", id: "c1", input: { path: "todo.md" } }, { done: true }]);
    server.answer([{ text: "the model went on" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent, hooks: [allow] });
    const turn = session.send("note the plan");
    await running;
    const closing = engine.close();
    release();
    const outcome = await turn;
    assert.equal(outcome.ended, "cancelled", outcome.text);
    assert.equal(server.bodies.length, 1);
    await closing;
  } finally {
    server.close();
    await engine.close();
  }
});

const LAST_WORDS = `#!/usr/bin/env node
process.stdin.once("data", () => {
  const welcome = { protocol: 1, engine: { name: "last-words", version: "1", build: "x".repeat(4 * 1024 * 1024) }, home: "/", problems: [] };
  process.stdout.write(JSON.stringify({ id: 1, result: welcome }) + "\\n", () => process.exit(0));
});
`;

test("what the engine wrote before it stopped is read before its requests are failed", async () => {
  const folder = mkdtempSync(join(tmpdir(), "sdk-last-"));
  try {
    const program = join(folder, "engine.js");
    writeFileSync(program, LAST_WORDS);
    chmodSync(program, 0o755);
    for (let round = 0; round < 5; round += 1) {
      const engine = await createEngine({ binary: program });
      assert.equal(engine.welcome.engine.name, "last-words");
      await engine.close();
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

const CLOSE_FIRST = `#!/usr/bin/env node
const answer = (id, result) => process.stdout.write(JSON.stringify({ id, result }) + "\\n");
const lines = require("node:readline").createInterface({ input: process.stdin });
let turn = 0;
lines.on("line", (line) => {
  const { id, method } = JSON.parse(line);
  if (method === "hello") return answer(id, { protocol: 2, engine: { name: "close-first", version: "1", build: "1" }, home: "/", problems: [] });
  if (method === "session.send") return void (turn = id);
  if (id !== undefined) answer(id, null);
  if (method === "session.close") setTimeout(() => answer(turn, { ended: "cancelled", text: "", images: [], usage: {} }), 100);
});
lines.on("close", () => process.exit(0));
`;

test("a turn answered after its session closed still gets its outcome when the engine is closed", async () => {
  const folder = mkdtempSync(join(tmpdir(), "sdk-close-first-"));
  try {
    const program = join(folder, "engine.js");
    writeFileSync(program, CLOSE_FIRST);
    chmodSync(program, 0o755);
    const engine = await createEngine({ binary: program });
    const provider = createProvider(script("http://127.0.0.1:1"), { credentials: { get: async () => key, put: async () => undefined } });
    const agent = defineAgent({ name: "main", description: "Waits", instructions: "Wait.", model: provider("m1") });
    const session = await engine.session({ root: "/work", agent });
    const turn = session.send("go");
    await new Promise((resolve) => setTimeout(resolve, 50));
    await engine.close();
    assert.equal((await turn).ended, "cancelled");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
