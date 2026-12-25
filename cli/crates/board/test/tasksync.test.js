import assert from "node:assert/strict";
import { test } from "node:test";
import { adopted, heardTask, partly, reloaded } from "../page/tasksync.js";

const whole = { id: "a", title: "Refund", due: 1, updatedAt: 1, items: [{ id: "1" }, { id: "2", text: "x" }] };
const glimpse = { id: "b", title: "Cart", updatedAt: 2, glimpse: true, items: [] };

test("a patch changes only what it names and leaves the other tasks as they were", () => {
  const patch = { set: { title: "Refunds", updatedAt: 3 }, drop: ["due"], items: [[1, { id: "2", text: "xy" }], [2, { id: "3" }]], count: 3 };
  const cards = heardTask([glimpse, whole], { task: "a", patch });
  assert.deepEqual(cards[0], { id: "a", title: "Refunds", updatedAt: 3, items: [{ id: "1" }, { id: "2", text: "xy" }, { id: "3" }] });
  assert.equal(cards[1], glimpse);
  assert.equal(whole.items.length, 2);
});

test("a patch of a shorter conversation drops its end", () => {
  const [card] = heardTask([whole], { task: "a", patch: { set: {}, drop: [], items: [], count: 1 } });
  assert.deepEqual(card.items, [{ id: "1" }]);
});

test("a patch never fills a task the page holds only in part", () => {
  const cards = [glimpse];
  assert.equal(heardTask(cards, { task: "b", patch: { set: { title: "no" }, items: [], count: 0 } }), cards);
});

test("the whole task takes the place of its glimpse, a new one is added and a gone one leaves", () => {
  const cards = heardTask([glimpse], { task: "b", whole: { ...glimpse, glimpse: undefined } });
  assert.equal(partly(cards[0]), false);
  assert.deepEqual(heardTask(cards, { id: "c", updatedAt: 9 }).map((card) => card.id), ["c", "b"]);
  assert.deepEqual(heardTask(cards, { id: "b", gone: true }), []);
});

test("reading the board again keeps the open task whole", () => {
  const next = [{ ...whole, glimpse: true, items: [] }, glimpse];
  assert.deepEqual(reloaded([whole], next, "a"), [whole, glimpse]);
  assert.equal(reloaded([whole], next, ""), next);
});

test("an answer older than what the stream already told never takes a task back", () => {
  const merged = { id: "a", column: "done", updatedAt: 5, pull: { state: "MERGED" } };
  adopted(merged, { id: "a", column: "review", updatedAt: 4, pull: { state: "OPEN" } });
  assert.deepEqual([merged.column, merged.pull.state], ["done", "MERGED"]);
  adopted(merged, { id: "a", title: "Refund", updatedAt: 5 });
  assert.equal(merged.title, "Refund");
  adopted(merged, { id: "b", title: "Cart", updatedAt: 9 });
  adopted(merged, null);
  adopted(undefined, { id: "a" });
  assert.equal(merged.title, "Refund");
});
