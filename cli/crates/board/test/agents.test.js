import assert from "node:assert/strict";
import { test } from "node:test";
import { joinedWith, settledUpTo } from "../page/agentitems.js";
import { apartOf, partEntry } from "../page/apart.js";
import { pendingAsk } from "../page/asking.js";
import { permitted } from "../page/permitted.js";

const NOW = 1_000_000;
const row = (call, more = {}) => ({ id: `i-${call}-${more.at || 0}`, kind: "agent", own: true, call, label: `Look ${call}`, status: "running", at: NOW - 5000, ...more });
const ask = (from, more = {}) => ({ id: `q-${from}`, kind: "ask", ask: "permission", status: "pending", tool: "Bash", input: { command: "ls" }, from, ...more });
const card = (items) => ({ id: "c", column: "working", items });
const listed = (items, more) => apartOf(card(items), { now: NOW, ...more }).map((each) => [each.part.id, each.waits, each.failed, each.running]);

test("agents waiting for an answer come first and ended agents leave even if they failed", () => {
  const items = [row("a-1", { at: NOW - 9000 }), row("a-2"), ask("a-2"), row("a-3", { status: "failed", ended: NOW - 9000 }), row("a-4", { status: "failed", stopped: true, ended: NOW - 9000 }), row("a-5", { status: "done", ended: NOW - 9000 }), row("a-6", { status: "failed", ended: NOW - 1000 })];
  assert.deepEqual(listed(items), [["a-2", true, false, true], ["a-1", false, false, true], ["a-6", false, true, false]]);
  assert.deepEqual(listed(items, { now: NOW + 3000 }), [["a-2", true, false, true], ["a-1", false, false, true]]);
  assert.equal(partEntry(card(items), { kind: "agent", id: "a-5" }).name, "Look a-5");
  assert.equal(partEntry(card(items), { kind: "job", id: "a-5" }), null);
  assert.deepEqual(listed([row("a-1", { status: "done", at: 1, ended: 2 }), row("a-1", { at: 3 })]), [["a-1", false, false, true]]);
  assert.deepEqual(listed([row("old", { own: undefined })]), []);
});

test("an agent's question is found by its thread, and never marks a command of the main agent", () => {
  const items = [{ id: "b", kind: "tool", name: "Bash", input: { command: "ls" }, status: "done" }, ask("a-1", { status: "answered", choice: "yes" }), ask("a-2")];
  assert.equal(pendingAsk(card(items), "a-1"), null);
  assert.equal(pendingAsk(card(items), "a-2").from, "a-2");
  assert.equal(pendingAsk(card(items)).from, "a-2");
  assert.equal(permitted(items).size, 0);
  assert.equal(permitted([items[0], { ...items[1], from: null }]).size, 1);
});

test("only what may still change is read again, and it takes its place after what is settled", () => {
  const done = (id) => ({ id, status: "done" });
  assert.equal(settledUpTo([]), 0);
  assert.equal(settledUpTo([done(1), done(2)]), 1);
  assert.equal(settledUpTo([done(1), { id: 2, status: "running" }, done(3)]), 1);
  const before = { record: { state: "running" }, first: 0, items: [done(1), { id: 2, status: "running" }] };
  const found = { state: "idle", first: 0, from: 1, items: [done(2), done(3)] };
  const next = joinedWith(before, found);
  assert.deepEqual(next.items.map((item) => [item.id, item.status]), [[1, "done"], [2, "done"], [3, "done"]]);
  assert.deepEqual(next.record, { state: "idle" });
  assert.deepEqual(joinedWith(before, { first: 1, from: 1, items: [done(2)] }).items.map((item) => item.id), [2]);
  assert.deepEqual(joinedWith(before, { first: 9, from: 9, items: [done(9)] }).items.map((item) => item.id), [9]);
});
