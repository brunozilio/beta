import assert from "node:assert/strict";
import { test } from "node:test";
import { askedAside, readTask, taskHash } from "../page/address.js";

const VIEWS = [
  { id: "activity", route: "task" },
  { id: "review", route: "review" },
];
const A = "00000000-0000-4000-8000-00000000000a";
const B = "00000000-0000-4000-8000-00000000000b";

test("an address names one task and one of its views, so a reload and a shared link open the same", () => {
  for (const [hash, look] of [[`#/task/${A}`, "activity"], [`#/review/${A}`, "review"]]) {
    assert.deepEqual(readTask(hash, VIEWS), { id: A, look });
    assert.equal(taskHash({ id: A, look }, VIEWS), hash);
  }
  assert.equal(taskHash({ id: A }, VIEWS), `#/task/${A}`);
  assert.equal(readTask("#/settings/audit", VIEWS), null);
  assert.equal(readTask(`#/task/${A}/elsewhere`, VIEWS), null);
  assert.equal(readTask("#/task/short", VIEWS), null);
});

test("an address kept from when two tasks could be side by side opens the first", () => {
  assert.deepEqual(readTask(`#/task/${A}/review/${B}`, VIEWS), { id: A, look: "activity" });
  assert.deepEqual(readTask(`#/review/${A}/task/${B}`, VIEWS), { id: A, look: "review" });
  assert.deepEqual(readTask(`#/task/${A}/choose`, VIEWS), { id: A, look: "activity" });
});

test("a command-click or a middle click asks for a new tab, and any other click does not", () => {
  const click = (more) => ({ type: "click", button: 0, metaKey: false, ctrlKey: false, ...more });
  assert.equal(askedAside(click()), false);
  assert.equal(askedAside(click({ metaKey: true })), true);
  assert.equal(askedAside(click({ ctrlKey: true })), true);
  assert.equal(askedAside({ type: "auxclick", button: 1 }), true);
  assert.equal(askedAside({ type: "auxclick", button: 2 }), false);
});
