import assert from "node:assert/strict";
import { test } from "node:test";
import { defineHook } from "../src/index";
import { assembled, scripted, started } from "./scripted";

test("compacting fires the Compact hooks and their messages replace the conversation", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const focuses: string[] = [];
    const summary = defineHook({
      name: "summary",
      event: "Compact",
      run: (_ctx, { focus }) => {
        focuses.push(focus);
        return { messages: { from: 0, with: [{ role: "user" as const, blocks: [{ type: "text" as const, text: "summary" }] }] } };
      },
    });
    server.answer([{ text: "done" }, { done: true }]);
    const plain = await engine.session({ root: "/work", agent: world.agent, hooks: world.hooks });
    await plain.send("hello");
    assert.equal(await plain.compact(), false);
    assert.equal(plain.messages().length, 2);
    await plain.close();
    server.answer([{ text: "done" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: world.agent, hooks: [...world.hooks, summary] });
    await session.send("hello");
    assert.equal(await session.compact("the plan"), true);
    assert.deepEqual(focuses, ["the plan"]);
    assert.deepEqual(session.messages(), [{ role: "user", blocks: [{ type: "text", text: "summary" }] }]);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("a waiting session fires Idle and the message a hook asks for reaches the next wake", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    let finished = false;
    const nudge = defineHook({
      name: "nudge",
      event: "Idle",
      run: () => (finished ? { run: [{ kind: "message" as const, text: "build finished" }] } : {}),
    });
    const session = await engine.session({ root: "/work", agent: world.agent, hooks: [...world.hooks, nudge] });
    assert.equal(await session.waiting(), false);
    finished = true;
    assert.equal(await session.waiting(), true);
    server.answer([{ text: "done" }, { done: true }]);
    await session.wake("Woken up.");
    const said = JSON.stringify(session.messages()[0]);
    assert.ok(said.includes("Woken up.") && said.includes("build finished"), said);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});
