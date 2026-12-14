import assert from "node:assert/strict";
import { test } from "node:test";
import type { SessionEvent } from "../src/types";
import { assembled, scripted, started } from "./scripted";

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
