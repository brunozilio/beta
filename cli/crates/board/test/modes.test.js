import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createModes, lastMode, modeOf } from "../page/modes.js";

function mounted({ card = { column: "working", planState: "accepted" }, drive = true, sandboxed = true, answers = true } = {}) {
  fakeDom();
  const kept = {};
  const sent = [];
  const store = { getItem: (key) => kept[key] ?? null, setItem: (key, value) => (kept[key] = value) };
  const modes = createModes({ card: () => card, may: () => drive, sandboxed: () => sandboxed, send: async (mode) => (sent.push(mode), answers), store });
  modes.paint();
  const [ask, edit, free] = modes.element.children;
  const on = () => modes.element.children.filter((each) => each.getAttribute("aria-checked") === "true").map((each) => each.textContent);
  return { modes, card, store, sent, ask, edit, free, on };
}

test("a task builds editing until told otherwise, one never planned asks, and free needs the sandbox", () => {
  assert.equal(modeOf({ column: "planning" }, true), "accept_edits");
  assert.equal(modeOf({ column: "review", planState: "none", items: [] }, true), "default");
  assert.equal(modeOf({ column: "review", planState: "pending", items: [{ kind: "verdict", approved: true }] }, true), "accept_edits");
  assert.equal(modeOf({ column: "review", buildMode: "bypass" }, true), "bypass");
  assert.equal(modeOf({ column: "review", buildMode: "bypass" }, false), "accept_edits");
});

test("one click moves the mode, which new tasks then start with", async () => {
  const { modes, store, sent, free, on } = mounted();
  assert.equal(modes.element.textContent, "AskEditFree");
  assert.deepEqual(on(), ["Edit"]);
  free.click();
  assert.deepEqual(on(), ["Free"]);
  await null;
  await null;
  assert.deepEqual([sent, lastMode(store)], [["bypass"], "bypass"]);
  free.click();
  assert.equal(sent.length, 1);
});

test("a refused change goes back and is not kept", async () => {
  const { store, ask, on } = mounted({ answers: false });
  ask.click();
  await null;
  await null;
  assert.deepEqual([on(), lastMode(store)], [["Edit"], ""]);
});

test("without a sandbox free only says why in its tooltip, and whoever may not drive changes nothing", () => {
  const { free, sent } = mounted({ sandboxed: false });
  free.click();
  assert.deepEqual(["aria-disabled", "data-tip", "aria-description"].map((name) => free.getAttribute(name)), ["true", "Needs the sandbox", "Needs the sandbox"]);
  assert.deepEqual(sent, []);
  const watching = mounted({ drive: false });
  watching.ask.click();
  assert.deepEqual([watching.sent, watching.free.getAttribute("data-tip")], [[], null]);
});
