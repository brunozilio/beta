import assert from "node:assert/strict";
import { test } from "node:test";
import { defineAgent, defineHook, defineSkill, defineTool } from "../src/index";
import type { Session } from "../src/types";
import { assembled, scripted, started } from "./scripted";

const allowed = defineHook({ name: "allowed", event: "PreToolUse", run: () => ({ allow: true as const }) });

interface Sent {
  system: string;
  said: string[];
}

const sent = (body: string): Sent => JSON.parse(body) as Sent;

test("an agent runs from code in a thread of its own, is carried on and reports back", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const scout = defineAgent({ name: "scout", description: "Looks around", instructions: "Look.", model: world.agent.model });
    server.answer([{ text: "first look" }, { done: true }]);
    server.answer([{ text: "second look" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: { ...world.agent, subagents: [scout] } });
    const ran = await session.agents.run(scout, "look around", "Look");
    assert.deepEqual(ran, { thread: "scout-1", report: "first look" });
    assert.equal(await session.agents.continue("scout-1", "look again"), "second look");
    assert.ok(sent(server.bodies[1]).said.includes("first look"), server.bodies[1]);
    assert.deepEqual(
      session.agents.threads().map((each) => `${each.id} ${each.state}`),
      ["scout-1 done"],
    );
    assert.equal(session.messages().length, 0);
    await assert.rejects(session.agents.run(world.agent, "no"), /no subagent/);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("a working agent hears what it is told after its next tool call, and a stopped one ends there", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    let session: Session | null = null;
    const steer = defineTool<{ how: string }>({
      name: "steer",
      description: "Steers the agent that calls it.",
      schema: { type: "object", properties: { how: { type: "string" } }, required: ["how"] },
      async run(ctx, args) {
        if (args.how === "tell") session?.agents.tell(ctx.agent.thread, "look left");
        if (args.how === "stop") session?.agents.stop(ctx.agent.thread);
        return "steered";
      },
    });
    const scout = defineAgent({ name: "scout", description: "Looks around", instructions: "Look.", model: world.agent.model, tools: [steer] });
    server.answer([{ call: "steer", id: "s1", input: { how: "tell" } }, { done: true }]);
    server.answer([{ text: "looked left" }, { done: true }]);
    server.answer([{ call: "steer", id: "s2", input: { how: "stop" } }, { done: true }]);
    server.answer([{ text: "never asked" }, { done: true }]);
    session = await engine.session({ root: "/work", agent: { ...world.agent, subagents: [scout] }, hooks: [allowed] });
    const told = await session.agents.run(scout, "look around");
    assert.equal(told.report, "looked left");
    assert.ok(
      sent(server.bodies[1]).said.some((said) => said.includes("look left")),
      server.bodies[1],
    );
    const asked = server.bodies.length;
    await session.agents.run(scout, "look again");
    assert.equal(server.bodies.length, asked + 1);
    assert.equal(session.agents.threads().find((each) => each.id === "scout-2")?.state, "stopped");
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("a skill loaded from code holds for the next message, and a hook lists the threads and names the task", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const review = defineSkill({ name: "review", description: "Reviews", instructions: "Read the diff." });
    const scout = defineAgent({ name: "scout", description: "Looks around", instructions: "Look.", model: world.agent.model });
    const seen: string[] = [];
    const watch = defineHook({
      name: "watch",
      event: "PreToolUse",
      run: async (ctx) => {
        seen.push(`skills ${ctx.skills().join(",")}`);
        seen.push(`threads ${(await ctx.threads()).map((each) => each.id).join(",")}`);
        await ctx.setTask("T-1");
        return { allow: true as const };
      },
    });
    const tasks: (string | undefined)[] = [];
    const tasked = defineHook({ name: "tasked", event: "PostModelCall", run: (_ctx, { call }) => void tasks.push(call.task) });
    server.answer([{ text: "looked" }, { done: true }]);
    server.answer([{ call: "note", id: "n1", input: { path: "a" } }, { done: true }]);
    server.answer([{ text: "done" }, { done: true }]);
    const main = { ...world.agent, subagents: [scout], skills: [review] };
    const session = await engine.session({ root: "/work", agent: main, hooks: [watch, tasked, ...world.hooks.slice(1)] });
    await session.agents.run(scout, "look");
    await session.agents.skill(review);
    await session.send("note it");
    assert.deepEqual(seen, ["skills review", "threads scout-1"]);
    assert.equal(tasks[tasks.length - 1], "T-1");
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("setAgent changes the main agent for the next turn and refuses what the session never declared", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    server.answer([{ text: "one" }, { done: true }]);
    server.answer([{ text: "two" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: world.agent });
    await session.send("first");
    await session.setAgent({ ...world.agent, instructions: "You write haiku." });
    await session.send("second");
    assert.ok(sent(server.bodies[1]).system.includes("You write haiku."), server.bodies[1]);
    const other = defineTool({ name: "other", description: "Another tool.", schema: { type: "object" }, run: async () => "x" });
    await assert.rejects(session.setAgent({ ...world.agent, tools: [other] }), /the tool other was not declared/);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("an assignment runs a subagent apart from the history it is given and answers its report", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const scout = defineAgent({ name: "scout", description: "Looks around", instructions: "Look.", model: world.agent.model });
    const starts: string[] = [];
    server.answer([{ text: "all clear" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: { ...world.agent, subagents: [scout] } });
    session.on((event) => void (event.type === "agent_start" && starts.push(`${event.id} ${event.agent}`)));
    const history = [
      { role: "user" as const, blocks: [{ type: "text" as const, text: "before" }] },
      { role: "assistant" as const, blocks: [{ type: "text" as const, text: "noted" }] },
    ];
    const report = await session.assign({ thread: "scout-4", agent: scout, prompt: "look", label: "Look", history });
    assert.equal(report, "all clear");
    assert.deepEqual(sent(server.bodies[0]).said, ["before", "noted", "look"]);
    assert.deepEqual(starts, ["scout-4 scout"]);
    assert.equal(session.messages().length, 0);
    await assert.rejects(session.assign({ thread: "x-1", agent: world.agent, prompt: "no" }), /no subagent/);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});
