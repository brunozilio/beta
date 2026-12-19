import assert from "node:assert/strict";
import { test } from "node:test";
import { defineAgent, defineHook, defineSkill } from "../src/index";
import type { Json } from "../src/types";
import { assembled, scripted, started } from "./scripted";

interface Sent {
  tools: string[];
  agent: { description: string; schema: { properties: Record<string, Json> } } | null;
}

const sent = (body: string): Sent => JSON.parse(body) as Sent;

const allowed = defineHook({ name: "allowed", event: "PreToolUse", run: () => ({ allow: true as const }) });

test("a session offers the model only the tools its channel declared", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    server.answer([{ text: "hello" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: world.agent, hooks: world.hooks });
    await session.send("hi");
    assert.deepEqual(sent(server.bodies[0]).tools, ["note"]);
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("subagents and skills add only the core's Agent and Skill, and a report carries no channel's tool", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const scout = defineAgent({ name: "scout", description: "Looks around", instructions: "Look.", model: world.agent.model });
    const review = defineSkill({ name: "review", description: "Reviews", instructions: "Read the diff." });
    const main = { ...world.agent, subagents: [scout], skills: [review] };
    server.answer([{ call: "Agent", id: "a1", input: { subagent_type: "scout", description: "Look", prompt: "look" } }, { done: true }]);
    server.answer([{ text: "all clear" }, { done: true }]);
    server.answer([{ text: "done" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent: main, hooks: [allowed] });
    const outcome = await session.send("check");
    assert.equal(outcome.ended, "done", outcome.text);
    const first = sent(server.bodies[0]);
    assert.deepEqual(first.tools, ["note", "Agent", "Skill"]);
    assert.ok(first.agent !== null && !/SendMessage|ListAgents/.test(first.agent.description), JSON.stringify(first.agent));
    const reported = session
      .messages()
      .flatMap((message) => message.blocks)
      .find((block) => block.type === "tool_result");
    assert.equal(reported?.type === "tool_result" ? reported.content : "", "all clear");
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});

test("the channel writes the Agent tool's description and adds its options", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const world = assembled(server.url);
    const scout = defineAgent({ name: "scout", description: "Looks around", instructions: "Look.", model: world.agent.model });
    server.answer([{ text: "ok" }, { done: true }]);
    const session = await engine.session({
      root: "/work",
      agent: { ...world.agent, subagents: [scout] },
      agentTool: {
        description: "Hands work to another agent of this channel.",
        options: [{ name: "isolation", schema: { type: "string", enum: ["worktree"] }, description: "Where it works" }],
      },
    });
    await session.send("hi");
    const agent = sent(server.bodies[0]).agent;
    assert.equal(agent?.description, "Hands work to another agent of this channel.");
    assert.ok(agent !== null && "isolation" in agent.schema.properties, JSON.stringify(agent));
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});
