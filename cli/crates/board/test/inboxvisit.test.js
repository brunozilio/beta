import assert from "node:assert/strict";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

fakeDom();
const motion = { matches: false };
globalThis.window.matchMedia = () => motion;
globalThis.getComputedStyle = () => ({ getPropertyValue: () => "" });
globalThis.document.documentElement = element("html");
const { createVisit, progressLine } = await import("../page/inboxvisit.js");
const { arrive } = await import("../page/inboxmotion.js");

test("the bar is what no longer waits over all that waited during the visit, arrivals included", () => {
  const visit = createVisit();
  visit.opened(["a", "b", "c", "d"]);
  assert.deepEqual(visit.seen(["a", "b", "c", "d"]), { left: 4, part: 0 });
  assert.deepEqual(visit.seen(["b", "c", "d"]), { left: 3, part: 1 / 4 });
  assert.deepEqual(visit.seen(["b", "c", "d", "e"]), { left: 4, part: 1 / 5 });
  assert.deepEqual(visit.seen(["a", "b", "c", "d", "e"]), { left: 5, part: 0 });
});

test("a visit goes on when the Inbox is opened again, and starts over once it was empty", () => {
  const visit = createVisit();
  visit.opened(["a", "b"]);
  visit.seen(["a", "b"]);
  visit.opened(["b"]);
  assert.deepEqual(visit.seen(["b"]), { left: 1, part: 1 / 2 });
  assert.deepEqual(visit.seen([]), { left: 0, part: 1 });
  visit.opened(["c"]);
  assert.deepEqual(visit.seen(["c"]), { left: 1, part: 0 });
});

test("the line says how many are left and hides with an empty Inbox", () => {
  const { element: line, update } = progressLine();
  assert.equal(line.hidden || line.hasAttribute("hidden"), true);
  update({ left: 6, part: 0.25 });
  assert.equal(line.hidden, false);
  assert.equal(line.textContent, "6 left");
  assert.equal(line.querySelector(".in-bar").children[0].style.width, "25%");
  update({ left: 0, part: 1 });
  assert.equal(line.hidden, true);
});

test("the next item rises into place, and stands still for whoever asked for less motion", () => {
  const ran = [];
  const detail = { animate: (frames, timing) => ran.push([frames[0].opacity, timing.duration]) };
  arrive(detail);
  motion.matches = true;
  arrive(detail);
  assert.deepEqual(ran, [[0, 220]]);
});
