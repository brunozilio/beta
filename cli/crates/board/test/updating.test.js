import assert from "node:assert/strict";
import { test } from "node:test";
import { answered, heldBack, standing, waitingSaid } from "../page/updating.js";

test("while an update waits only looking, staying in and the update itself go through", () => {
  const now = { phase: "waiting", waiting: 1 };
  assert.equal(heldBack(now, "POST", "/api/cards"), true);
  assert.equal(heldBack(now, "DELETE", "/api/cards/1"), true);
  assert.equal(heldBack(now, "GET", "/api/state"), false);
  assert.equal(heldBack(now, "POST", "/api/stay"), false);
  assert.equal(heldBack(now, "DELETE", "/api/server/update"), false);
  assert.equal(heldBack(null, "POST", "/api/cards"), false);
});

test("the cover comes with a lost server and goes with the new version or a failed update", () => {
  const open = { version: "1.0.0", covered: false };
  const shut = { version: "1.0.0", covered: true };
  assert.equal(answered({ problem: true }, open), "cover");
  assert.equal(answered({ version: "1.0.0", updating: { phase: "installing" } }, open), "cover");
  assert.equal(answered({ version: "1.0.0", updating: { phase: "waiting" } }, open), "wait");
  assert.equal(answered({ version: "1.0.1", updating: null }, shut), "again");
  assert.equal(answered({ gone: true }, shut), "again");
  assert.equal(answered({ version: "1.0.0", updating: null }, shut), "lift");
  assert.equal(answered({ version: "1.0.0", updating: null }, open), "wait");
});

test("the line counts the tasks and says none when there is none", () => {
  assert.equal(waitingSaid(0), "");
  assert.equal(waitingSaid(1), "Waiting for 1 task to finish.");
  assert.equal(waitingSaid(3), "Waiting for 3 tasks to finish.");
});

test("the version is up to date only when that is known", () => {
  assert.deepEqual(standing({ next: "1.1.0", known: true }), { note: "1.1.0 available", fresh: false });
  assert.equal(standing({ next: null, known: true, unread: "" }).fresh, true);
  assert.equal(standing({ next: null, known: false }).fresh, false);
  assert.equal(standing({ next: null, known: true, unread: "GitHub is away" }).fresh, false);
});
