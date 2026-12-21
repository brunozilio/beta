import assert from "node:assert/strict";
import { test } from "node:test";
import { clamp, dragged, folding, kept, LEAP, STEP, stepped, tapped } from "../page/sash.js";

function memory() {
  const kept = new Map();
  return { getItem: (key) => kept.get(key) ?? null, setItem: (key, value) => kept.set(key, String(value)), removeItem: (key) => kept.delete(key) };
}

test("a panel snapped closed stays closed for the next visit and opens again when asked", () => {
  const store = memory();
  const classes = new Set();
  const panel = { inert: false, classList: { toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)) } };
  const first = folding("stages", () => panel, store);
  assert.equal(first.shut(), false);
  first.onShut(true);
  assert.ok(classes.has("shut") && panel.inert);
  const next = folding("stages", () => panel, store);
  assert.equal(next.shut(), true);
  next.onShut(false);
  assert.ok(!classes.has("shut") && !panel.inert);
  assert.equal(folding("stages", () => panel, store).shut(), false);
});

test("a size stays between the panel's minimum and maximum", () => {
  assert.equal(clamp(100, 240, 520), 240);
  assert.equal(clamp(900, 240, 520), 520);
  assert.equal(clamp(300.4, 240, 520), 300);
  assert.equal(clamp(300, 240, 100), 240);
});

test("dragging follows the pointer, the other way for a panel on the far side", () => {
  assert.deepEqual(dragged({ from: 300, moved: 40, min: 240, max: 520 }), { width: 340, shut: false });
  assert.deepEqual(dragged({ from: 300, moved: 40, invert: true, min: 240, max: 520 }), { width: 260, shut: false });
  assert.deepEqual(dragged({ from: 300, moved: 900, min: 240, max: 520 }), { width: 520, shut: false });
});

test("dragging a side panel well below its minimum snaps it closed, and only a panel that may close", () => {
  assert.deepEqual(dragged({ from: 300, moved: -200, min: 240, max: 520, collapsible: true }), { width: 240, shut: true });
  assert.deepEqual(dragged({ from: 300, moved: -100, min: 240, max: 520, collapsible: true }), { width: 240, shut: false });
  assert.deepEqual(dragged({ from: 300, moved: -200, min: 240, max: 520 }), { width: 240, shut: false });
  assert.deepEqual(dragged({ from: 0, moved: 130, min: 240, max: 520, collapsible: true }), { width: 240, shut: false });
});

test("arrows resize by a small step and shift by a large one, home and end go to the limits", () => {
  const at = { width: 300, min: 240, max: 520 };
  assert.deepEqual(stepped({ ...at, key: "ArrowRight" }), { width: 300 + STEP, shut: false });
  assert.deepEqual(stepped({ ...at, width: 400, key: "ArrowLeft", shift: true }), { width: 400 - LEAP, shut: false });
  assert.deepEqual(stepped({ ...at, key: "ArrowLeft", shift: true }), { width: 240, shut: false });
  assert.deepEqual(stepped({ ...at, key: "ArrowRight", invert: true }), { width: 300 - STEP, shut: false });
  assert.deepEqual(stepped({ ...at, key: "Home" }), { width: 240, shut: false });
  assert.deepEqual(stepped({ ...at, key: "End" }), { width: 520, shut: false });
  assert.equal(stepped({ ...at, key: "a" }), null);
});

test("a closed panel opens at its minimum with the arrow that grows it, and enter flips one that may close", () => {
  const at = { width: 0, min: 240, max: 520, shut: true, collapsible: true };
  assert.deepEqual(stepped({ ...at, key: "ArrowRight" }), { width: 240, shut: false });
  assert.equal(stepped({ ...at, key: "ArrowLeft" }), null);
  assert.deepEqual(stepped({ ...at, key: "Enter" }), { width: 0, shut: false });
  assert.equal(stepped({ ...at, key: "Enter", collapsible: false }), null);
});

test("a kept size is read per panel and nothing kept reads as none", () => {
  const store = { getItem: (key) => ({ "board.size.side-w": "280" })[key] ?? null };
  assert.equal(kept("side-w", store), 280);
  assert.equal(kept("agent-w", store), 0);
});

test("a tap on the border of a closed column opens it again, and only a tap that did not drag", () => {
  assert.equal(tapped({ closed: true, far: 0, opens: "Show stages" }), true);
  assert.equal(tapped({ closed: true, far: 2, opens: "Show stages" }), true);
  assert.equal(tapped({ closed: true, far: 40, opens: "Show stages" }), false);
  assert.equal(tapped({ closed: false, far: 0, opens: "Show stages" }), false);
  assert.equal(tapped({ closed: true, far: 0, opens: undefined }), false);
});
