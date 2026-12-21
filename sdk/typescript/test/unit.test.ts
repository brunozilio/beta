import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineError, createProvider, defineAgent, defineHook, defineTool } from "../src/index";
import { Peer } from "../src/peer";
import { tally } from "../src/spend";
import { Turn } from "../src/turn";
import type { Json, ProviderDefinition, SessionEvent } from "../src/types";
import * as wire from "../src/wire";

const definition: ProviderDefinition = {
  info: { id: "script", name: "Script", label: "Script", access: "key", window: 1000, framing: "ndjson" },
  settings: [["max_output_tokens", "100"]],
  base: () => "http://127.0.0.1",
  headers: () => [],
  encode: async () => ({ call: { url: "http://127.0.0.1", headers: [], body: "{}" }, state: {} }),
  frame: () => [],
  classify: (status, body) => ({ kind: "provider", message: `${status} ${body}`, retry_after_ms: null }),
  catalog: async () => [],
};

const provider = createProvider(definition, { credentials: { get: async () => null, put: async () => undefined } });

test("two peers answer each other's requests and a request made while answering carries within", async () => {
  const lines: string[] = [];
  let other: Peer | null = null;
  const engine: Peer = new Peer({
    write: (line) => other?.receive(new TextEncoder().encode(line)),
    handle: async (asked): Promise<Json> => {
      const base: Json = await engine.request("base", null);
      return Number(asked.params) * 2 + Number(base);
    },
    notified: () => undefined,
  });
  other = new Peer({
    write: (line) => {
      lines.push(line);
      engine.receive(new TextEncoder().encode(line));
    },
    handle: async () => 1,
    notified: () => undefined,
  });
  assert.equal(await other.request("double", 20), 41);
  assert.ok(lines.some((line) => line.includes('"result":1')));
});

test("a request to a closed peer fails with the reason it closed", async () => {
  const peer = new Peer({ write: () => undefined, handle: async () => null, notified: () => undefined });
  const asked = peer.request("anything", null);
  peer.close("the engine stopped");
  await assert.rejects(asked, /the engine stopped/);
  await assert.rejects(peer.request("again", null), /the engine stopped/);
});

test("an error answer becomes a EngineError with its data", async () => {
  let peer: Peer | null = null;
  peer = new Peer({ write: () => undefined, handle: async () => null, notified: () => undefined });
  const asked = peer.request("fail", null);
  peer.receive(new TextEncoder().encode('{"id":1,"error":{"message":"do this next","data":{"kind":"network"}}}\n'));
  try {
    await asked;
    throw new Error("it should have failed");
  } catch (error) {
    assert.ok(error instanceof EngineError);
    assert.equal((error as EngineError).message, "do this next");
    assert.deepEqual((error as EngineError).data, { kind: "network" });
  }
});

test("define refuses what it cannot use and starts metadata empty", () => {
  assert.throws(() => defineTool({ name: "bad name", description: "x", schema: {}, run: async () => "" }), /not usable/);
  assert.throws(() => defineTool({ name: "Tool", description: "x", schema: null, run: async () => "" }), /no schema/);
  const tool = defineTool({ name: "Tool", description: "x", schema: { type: "object" }, run: async () => "" });
  assert.deepEqual(tool.metadata, {});
  const hook = defineHook({ name: "guard", event: "PreToolUse", run: () => ({ allow: true }) });
  assert.equal(hook.event, "PreToolUse");
  const agent = defineAgent({ name: "main", description: "d", instructions: "i", model: provider("m1", { effort: "low" }) });
  assert.equal(agent.model.effort, "low");
  assert.equal(agent.model.provider.id, "script");
});

test("a provider instance makes models with their effort", () => {
  const model = provider("m1");
  assert.equal(model.effort, "medium");
  assert.equal(model.with({ effort: "high" }).effort, "high");
  assert.equal(provider.settings.max_output_tokens, "100");
});

test("the wire forms fill every field the engine reads", () => {
  assert.deepEqual(wire.frame({ type: "sse", event: "e", data: "d" }), { kind: "sse", event: "e", data: "d" });
  const usage = wire.event({ type: "usage", usage: { input: 1, output: 2, cache_read: null, cache_write: null, credits: null } });
  assert.deepEqual((usage as { usage: Json[] }).usage, {
    input: 1,
    output: 2,
    cache_read: null,
    cache_write: null,
    cache_writes: null,
    credits: null,
  });
  const model = wire.model({ id: "m1", label: "M1", provider: "script", window: 10, capabilities: null }, "script");
  assert.equal((model as { id: string }).id, "script:m1");
  assert.equal((model as { description: string | null }).description, null);
  const told = wire.model({ id: "m2", label: "M2", provider: "script", window: null, capabilities: null, description: "Fast, for small edits" }, "script");
  assert.equal((told as { description: string | null }).description, "Fast, for small edits");
  assert.deepEqual(wire.config(null), null);
});

test("a model id is prefixed with its provider unless it already starts with it", () => {
  const listed = (id: string) => (wire.model({ id, label: id, provider: "ollama", window: null, capabilities: null }, "ollama") as { id: string }).id;
  assert.equal(listed("llama3:8b"), "ollama:llama3:8b");
  assert.equal(listed("ollama:llama3:8b"), "ollama:llama3:8b");
});

test("spend adds the calls up by part and by model", () => {
  const spend = tally([
    { part: "main", model: "m1", at: 0, input: 10, output: 2, cost: 0.5 },
    { part: "explore-1", model: "m2", at: 1, input: 5, output: 1 },
  ]);
  assert.equal(spend.total.input, 15);
  assert.equal(spend.total.cost, 0.5);
  assert.deepEqual(
    spend.byPart.map((each) => each.part),
    ["main", "explore-1"],
  );
});

test("a turn yields its events in order and then its outcome", async () => {
  let answer: (value: Json) => void = () => undefined;
  const turn = new Turn(new Promise((resolve) => (answer = resolve)), () => undefined);
  turn.push({ type: "turn_start" });
  turn.push({ type: "text", text: "hi" });
  setTimeout(() => answer({ text: "hi", input: 1, output: 1, ended: "done" }), 5);
  const seen: SessionEvent["type"][] = [];
  for await (const event of turn) seen.push(event.type);
  assert.deepEqual(seen, ["turn_start", "text"]);
  assert.equal((await turn).ended, "done");
});

function listening(limit?: number): { peer: Peer; heard: string[] } {
  const heard: string[] = [];
  const side = { write: () => undefined, handle: async () => null, notified: (method: string) => void heard.push(method) };
  return { peer: new Peer(side, limit), heard };
}

test("a line that is JSON but not an object is ignored and the peer goes on", async () => {
  const { peer, heard } = listening();
  const asked = peer.request("anything", null);
  peer.receive(new TextEncoder().encode('null\n7\n"text"\n[1,2]\n{"method":"note","params":null}\n{"id":1,"result":"still here"}\n'));
  assert.deepEqual(heard, ["note"]);
  assert.equal(await asked, "still here");
});

test("a line cut across many chunks is read once it ends, with the lines that came in the same chunk", () => {
  const { peer, heard } = listening();
  const long = JSON.stringify({ method: "long", params: "é".repeat(50_000) });
  const bytes = new TextEncoder().encode(`${long}\n{"method":"second"}\n{"method":"third"}\n{"method":"cut"`);
  for (let at = 0; at < bytes.length; at += 1000) peer.receive(bytes.subarray(at, at + 1000));
  assert.deepEqual(heard, ["long", "second", "third"]);
  peer.receive(new TextEncoder().encode("}\n"));
  assert.deepEqual(heard, ["long", "second", "third", "cut"]);
});

test("a line longer than the limit closes the peer and fails what was waiting", async () => {
  const { peer, heard } = listening(64);
  const asked = peer.request("anything", null);
  peer.receive(new TextEncoder().encode('{"method":"fits"}\n'));
  peer.receive(new TextEncoder().encode(`{"method":"${"x".repeat(100)}`));
  await assert.rejects(asked, /longer than the limit/);
  peer.receive(new TextEncoder().encode('"}\n{"method":"late"}\n'));
  assert.deepEqual(heard, ["fits"]);
});
