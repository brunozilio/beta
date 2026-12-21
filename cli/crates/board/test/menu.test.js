import assert from "node:assert/strict";
import { test } from "node:test";
import { filtered, firstAt, moved, placed } from "../page/menu.js";
import { tipAt } from "../page/tips.js";

const groups = [
  { items: [{ label: "Your account" }, { label: "Toggle theme" }] },
  { label: "Language", items: [{ label: "English", note: "Inglês", on: true }, { label: "Português", note: "Portuguese" }] },
];

test("the menu's filter keeps the rows whose label or note holds the words, and drops the groups left empty", () => {
  assert.equal(filtered(groups, "  "), groups);
  assert.deepEqual(filtered(groups, "PORTUGUESE"), [{ label: "Language", items: [groups[1].items[1]] }]);
  assert.deepEqual(filtered(groups, "nothing"), []);
});

test("the arrows move through the rows and wrap, Home and End go to the ends", () => {
  assert.equal(moved(0, "ArrowDown", 4), 1);
  assert.equal(moved(3, "ArrowDown", 4), 0);
  assert.equal(moved(0, "ArrowUp", 4), 3);
  assert.equal(moved(-1, "ArrowDown", 4), 0);
  assert.equal(moved(-1, "ArrowUp", 4), 3);
  assert.equal(moved(2, "Home", 4), 0);
  assert.equal(moved(0, "End", 4), 3);
  assert.equal(moved(2, "x", 4), 2);
  assert.equal(moved(0, "ArrowDown", 0), -1);
});

test("the menu opens on the row that is ticked, and on the first match while filtering", () => {
  const rows = groups.flatMap((group) => group.items);
  assert.equal(firstAt(rows, false), 2);
  assert.equal(firstAt(rows, true), 0);
  assert.equal(firstAt(rows.slice(0, 2), false), 0);
  assert.equal(firstAt([], false), -1);
});

test("the menu opens above its button when asked or when there is no room below, and stays inside the window", () => {
  const room = { width: 1000, height: 800 };
  const size = { width: 240, height: 300 };
  assert.deepEqual(placed({ left: 10, top: 100, bottom: 136 }, size, room, "bottom"), { left: 10, top: 142, origin: "top left" });
  assert.deepEqual(placed({ left: 10, top: 740, bottom: 776 }, size, room, "top"), { left: 10, top: 434, origin: "bottom left" });
  assert.equal(placed({ left: 10, top: 700, bottom: 736 }, size, room).origin, "bottom left");
  assert.equal(placed({ left: 900, top: 10, bottom: 40 }, size, room, "bottom").left, 752);
  assert.equal(placed({ left: 2, top: 20, bottom: 50 }, size, room, "top").top, 8);
});

test("a tooltip sits beside a collapsed rail's button and below any other", () => {
  const box = { left: 10, right: 46, top: 100, bottom: 136, width: 36, height: 36 };
  assert.deepEqual(tipAt(box, "right"), { left: 54, top: 118 });
  assert.deepEqual(tipAt(box, "bottom"), { left: 28, top: 144 });
  assert.deepEqual(tipAt(box, "top"), { left: 28, top: 92 });
});
