import assert from "node:assert/strict";
import { createServer } from "node:http";
import { test } from "node:test";
import { defineAgent, defineHook, defineTool } from "../src/index";
import type { SessionEvent } from "../src/types";
import { assembled, scripted, started } from "./scripted";

interface Collector {
  url: string;
  bodies: string[];
  close(): void;
}

async function collector(): Promise<Collector> {
  const bodies: string[] = [];
  const server = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => (body += new TextDecoder().decode(chunk)));
    request.on("end", () => {
      bodies.push(body);
      response.writeHead(200, { "content-type": "application/json" });
      response.end("{}");
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  const address = server.address();
  const port = typeof address === "object" && address !== null ? address.port : 0;
  return { url: `http://127.0.0.1:${port}`, bodies, close: () => server.close() };
}

async function until(check: () => boolean): Promise<void> {
  for (let tries = 0; tries < 100 && !check(); tries += 1) await new Promise((wait) => setTimeout(wait, 20));
}

test("a tool call and its result carry the id the model gave the call", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    server.answer([{ call: "note", id: "call-7", input: { path: "a" } }, { done: true }]);
    server.answer([{ text: "done" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: world.agent, hooks: world.hooks });
    const events: SessionEvent[] = [];
    const turn = session.send("note it");
    for await (const event of turn) events.push(event);
    const ids = events.flatMap((event) => (event.type === "tool_call" || event.type === "tool_result" ? [`${event.type} ${event.id}`] : []));
    assert.deepEqual(ids, ["tool_call call-7", "tool_result call-7"]);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("what a tool writes in the session's metadata reaches the next hook of the turn", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const seen: string[] = [];
    const mark = defineTool<{ path: string }>({
      name: "mark",
      description: "Marks a path.",
      schema: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
      async run(ctx, args) {
        ctx.session.metadata = { ...ctx.session.metadata, marked: args.path };
        return "marked";
      },
    });
    const after = defineHook({
      name: "after",
      event: "PostToolUse",
      run: (ctx) => void seen.push(String(ctx.session.metadata.marked)),
    });
    const allowed = defineHook({ name: "allowed", event: "PreToolUse", run: () => ({ allow: true as const }) });
    const agent = defineAgent({ ...world.agent, tools: [mark] });
    server.answer([{ call: "mark", id: "m1", input: { path: "b.md" } }, { done: true }]);
    server.answer([{ text: "done" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent, hooks: [allowed, after] });
    await session.send("mark it");
    assert.deepEqual(seen, ["b.md"]);
    assert.equal(session.metadata.marked, "b.md");
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("spans a hook and the engine open are exported with the engine's own", async (t) => {
  const traces = await collector();
  const engine = await started(t, { endpoint: traces.url });
  if (engine === null) {
    traces.close();
    return;
  }
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const checked = defineHook({
      name: "checked",
      event: "PreToolUse",
      run: (ctx) => {
        const span = ctx.span.child("guard.check", { "guard.tool": "note" });
        span.event("looked");
        span.end();
        return { allow: true as const };
      },
    });
    server.answer([{ call: "note", id: "c1", input: { path: "a" } }, { done: true }]);
    server.answer([{ text: "done" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: world.agent, hooks: [checked] });
    await session.send("note it");
    await session.close();
    await until(() => traces.bodies.some((body) => body.includes("guard.check")));
    const sent = traces.bodies.join("\n");
    assert.ok(sent.includes("guard.check") && sent.includes("guard.tool") && sent.includes("invoke_agent"), sent);
    engine.span("channel.startup", { "channel.name": "test" }).end();
  } finally {
    server.close();
    await engine.close();
  }
  await until(() => traces.bodies.some((body) => body.includes("channel.startup")));
  traces.close();
  assert.ok(
    traces.bodies.some((body) => body.includes("channel.startup")),
    traces.bodies.join("\n"),
  );
});

test("a tool is told the turn it runs in and who started it", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const told: string[] = [];
    const where = defineTool<Record<string, never>>({
      name: "where",
      description: "Says where it runs.",
      schema: { type: "object", properties: {} },
      readOnly: true,
      async run(ctx) {
        told.push(`${ctx.turn.number} ${ctx.by.kind === "agent" ? ctx.by.thread : ctx.by.hook}`);
        return "here";
      },
    });
    const allowed = defineHook({ name: "allowed", event: "PreToolUse", run: () => ({ allow: true as const }) });
    const agent = defineAgent({ ...world.agent, tools: [where] });
    server.answer([{ call: "where", id: "w1", input: {} }, { done: true }]);
    server.answer([{ text: "done" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent, hooks: [allowed] });
    await session.send("where are you?");
    assert.deepEqual(told, ["1 main"]);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});
