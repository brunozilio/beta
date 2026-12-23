import assert from "node:assert/strict";
import { test } from "node:test";
import { usersOf } from "../page/accountview.js";
import { lacking, lastPicked, runsOn } from "../page/lastmodels.js";
import { broke } from "../page/reason.js";

const OPUS = "claude:claude-opus-5-6";
const GPT = "openai:gpt-6.3";

test("a new task starts with the last choice, without the models of an account that left", () => {
  const picked = { model: GPT, effort: "max", tiers: { execute: { model: OPUS }, build_small: { model: GPT }, review: { model: "off" }, plan_small: { effort: "high" } } };
  assert.deepEqual(lastPicked(picked, { models: [OPUS, GPT] }), picked);
  assert.deepEqual(lastPicked(picked, { models: [OPUS] }), { model: "", effort: "max", tiers: { execute: { model: OPUS }, review: { model: "off" }, plan_small: { effort: "high" } } });
  assert.equal(lastPicked(picked, { models: [], listing: true }).model, GPT);
  assert.deepEqual(lastPicked({}, { models: [OPUS] }), { model: "", tiers: {} });
});

test("a task lacks its account until one of that provider is back", () => {
  const card = { state: "failed", needs: "account:claude", items: [{ kind: "error", text: "claude is not connected yet" }] };
  assert.deepEqual(lacking(card, { models: [GPT] }), { kind: "account", provider: "claude" });
  assert.equal(lacking(card, { models: [OPUS] }), null);
  assert.equal(lacking({ ...card, state: "running" }, { models: [] }), null);
  assert.deepEqual(lacking({ ...card, needs: "model" }, { models: [OPUS] }), { kind: "model", provider: "" });
  assert.equal(lacking({ ...card, needs: "" }, { models: [] }), null);
  assert.equal(broke(card).lead, "Claude is disconnected");
});

test("the open tasks of an account are the ones its provider still runs, on that account", () => {
  const card = { column: "working", model: GPT, tiers: { execute: { model: OPUS } }, owner: { id: "ana" } };
  assert.equal(runsOn(card, "claude", "own"), true);
  assert.equal(runsOn(card, "openai", "own"), false);
  assert.equal(runsOn({ ...card, column: "planning" }, "openai", "own"), true);
  assert.equal(runsOn({ ...card, column: "done" }, "claude", "own"), false);
  const served = { ...card, served: { provider: "claude", from: "server" } };
  assert.deepEqual(["own", "server"].map((who) => runsOn(served, "claude", who)), [false, true]);
  const row = { kind: "ai", id: "claude", who: "own" };
  assert.equal(usersOf(row, [card, served, { ...card, owner: { id: "rui" } }], "ana"), 1);
  assert.equal(usersOf({ ...row, who: "server" }, [card, served], "ana"), 2);
});
