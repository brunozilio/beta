import assert from "node:assert/strict";
import { test } from "node:test";
import { busySaid, frontable, lineOf, pausedSaid, placeSaid, placeShort, resumed, stepped, whyWaits } from "../page/lanes.js";

test("the limit goes from one to eight and then to none, and stops at both ends", () => {
  const up = [1];
  while (up.at(-1)) up.push(stepped(up.at(-1), 1));
  assert.deepEqual(up, [1, 2, 3, 4, 5, 6, 7, 8, 0]);
  assert.deepEqual([stepped(1, -1), stepped(0, 1), stepped(0, -1), stepped(null, -1)], [1, 0, 8, 8]);
});

test("a task the restart cut says when it resumes, and that it resumed until its turn ends", () => {
  const soon = { lane: { place: 0, after: 90_000 } };
  assert.match(placeSaid(soon, 1_000), /^Resumes at /);
  assert.equal(placeSaid({ lane: { place: 2, after: 90_000 } }, 100_000), "In the queue, #2");
  const note = { kind: "note", about: "restart" };
  assert.equal(resumed({ state: "running", items: [{ kind: "user" }, note, { kind: "tool" }] }), true);
  assert.equal(resumed({ state: "running", items: [note, { kind: "user" }] }), false);
  assert.equal(resumed({ state: "running", items: [note, { kind: "result" }] }), false);
  assert.equal(resumed({ state: "failed", items: [note] }), false);
  assert.equal(resumed({ state: "running" }), false);
});

test("a task held for want of disk says so in place of its number in the queue", () => {
  assert.equal(placeSaid({ lane: { place: 2, full: true } }), "Waiting for disk space");
  assert.equal(placeSaid({ lane: { place: 2, full: false } }), "In the queue, #2");
});

test("a paused queue says who paused it, on the card and at its line", () => {
  const card = { lane: { name: "working", place: 2, paused: true } };
  assert.deepEqual([placeSaid(card), placeShort(card)], ["Waiting for the queue", "Waiting for the queue"]);
  assert.equal(whyWaits(card, { paused: "", working: { paused: true } }), "Queue paused");
  assert.equal(whyWaits(card, { paused: "update" }), "Queue paused by the update");
  assert.deepEqual([pausedSaid({ paused: "", working: { paused: true } }, "working"), pausedSaid({ paused: "update" }, "working"), pausedSaid({ paused: "", working: { paused: true } }, "planning"), pausedSaid(undefined, "working")], ["Queue paused", "Queue paused by the update", "In the queue", "In the queue"]);
});

test("a card in the queue says its place and what it waits for", () => {
  const card = { lane: { name: "working", place: 2 } };
  assert.equal(placeShort(card), "#2 in the queue");
  assert.equal(whyWaits(card, { working: { limit: 3, busy: 3 } }), "Waiting for room: 3 of 3 in use");
  assert.equal(whyWaits(card, { working: { limit: null, busy: 3 } }), "");
  assert.equal(whyWaits({}, {}), "");
  assert.deepEqual([frontable(card), frontable({ lane: { place: 1 } }), frontable({})], [true, false, false]);
});

test("the queue is in the order it starts, and a limit under what runs says when it holds again", () => {
  const card = (id, place, at) => ({ id, lane: { place, at } });
  assert.deepEqual(lineOf([card("c", 2, 5), { id: "x" }, card("b", 1, 9), card("a", 1, 3)]).map((each) => each.id), ["a", "b", "c"]);
  assert.deepEqual([{ limit: 2, busy: 2 }, { limit: 2, busy: 3 }, { limit: 1, busy: 3 }, { busy: 5 }, {}].map(busySaid), ["2 now", "3 now, back to 2 once one finishes", "3 now, back to 1 once some finish", "5 now", "0 now"]);
});
