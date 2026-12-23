import assert from "node:assert/strict";
import { test } from "node:test";
import { placeSaid, resumed, stepped } from "../page/lanes.js";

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
