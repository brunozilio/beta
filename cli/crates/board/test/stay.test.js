import assert from "node:assert/strict";
import { test } from "node:test";
import { createStay, watchUse } from "../page/stay.js";

const MINUTE = 60000;

test("a page in use tells the server at once and then once an hour at most, and an unused one says nothing", async () => {
  let time = 0;
  let sent = 0;
  const used = createStay({ send: async () => void sent++, now: () => time });
  await used();
  for (time = MINUTE; time < 60 * MINUTE; time += MINUTE) await used();
  assert.equal(sent, 1);
  time = 5 * 60 * MINUTE;
  assert.equal(sent, 1);
  await used();
  assert.equal(sent, 2);
});

test("a server that did not hear is told again a minute later, not at every key", async () => {
  let time = 0;
  let sent = 0;
  const used = createStay({ send: async () => (sent++, Promise.reject(new Error("off"))), now: () => time });
  for (let key = 0; key < 20; key++) await used();
  assert.equal(sent, 1);
  time = MINUTE;
  await used();
  assert.equal(sent, 2);
});

test("only a hand on the page is use", () => {
  const page = new EventTarget();
  let uses = 0;
  watchUse(() => uses++, page);
  for (const name of ["message", "focus", "visibilitychange", "scroll"]) page.dispatchEvent(new Event(name));
  assert.equal(uses, 0);
  for (const name of ["pointerdown", "keydown", "wheel"]) page.dispatchEvent(new Event(name));
  assert.equal(uses, 3);
});
