import assert from "node:assert/strict";
import { test } from "node:test";
import { createPressing } from "../page/pressing.js";
import { element, fakeDom } from "./fakedom.js";

fakeDom();
Object.assign(document, { addEventListener: () => {}, removeEventListener: () => {} });
window.getSelection = () => null;
const later = [];
globalThis.setTimeout = (work) => later.push(work);
globalThis.requestAnimationFrame = (work) => later.push(work);
const settle = () => {
  while (later.length) later.shift()();
};
const heard = (target, name, more = {}) => target.dispatchEvent(Object.assign(new Event(name), more));

test("nothing is drawn between a press and its release, and what waited is drawn once after it", () => {
  const inner = element("div");
  let drawn = 0;
  const pressing = createPressing(inner, { repaint: () => (drawn += 1) });
  assert.equal(pressing.waits(), false);
  heard(inner, "pointerdown", { button: 0 });
  assert.ok(pressing.waits() && pressing.waits());
  pressing.turn(() => assert.equal(pressing.waits(), false));
  assert.ok(pressing.waits());
  heard(window, "pointerup");
  assert.equal(drawn, 0);
  settle();
  assert.equal(drawn, 1);
  assert.equal(pressing.waits(), false);
  heard(inner, "pointerdown", { button: 0 });
  heard(window, "pointercancel");
  settle();
  assert.equal(drawn, 1);
});
