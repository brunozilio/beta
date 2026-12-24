import assert from "node:assert/strict";
import { test } from "node:test";
import { waited, watchPresses } from "../page/pressed.js";

const later = (ms) => new Promise((done) => setTimeout(done, ms));

function pressing() {
  let now = 1000;
  let press = null;
  watchPresses({ addEventListener: (_name, heard) => (press = heard) }, () => now);
  const button = { on: false, matches: (list) => Boolean(button.speaks) && list.includes("aria-busy"), toggleAttribute: (_name, on) => (button.on = on) };
  return { button, press: () => press({ target: { closest: () => button } }), pass: (ms) => (now += ms), clock: () => now };
}

test("the button pressed shows it waits only while the server takes long, and stops when it answers or fails", async () => {
  const { button, press, clock } = pressing();
  press();
  waited(Promise.resolve(), clock);
  await later(200);
  assert.equal(button.on, false);
  for (const end of ["resolve", "reject"]) {
    const { promise, ...ends } = Promise.withResolvers();
    press();
    waited(promise, clock);
    await later(200);
    assert.equal(button.on, true);
    ends[end]();
    await later(0);
    assert.equal(button.on, false);
  }
});

test("a call that no press began, or one whose button already speaks, marks nothing", async () => {
  const { button, press, pass, clock } = pressing();
  press();
  pass(1000);
  waited(later(300), clock);
  button.speaks = true;
  press();
  waited(later(300), clock);
  await later(220);
  assert.equal(button.on, false);
});
