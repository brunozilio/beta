import assert from "node:assert/strict";
import { test } from "node:test";
import { attachMenu, filtered, firstAt, moved, numbered, openMenu, placed, steered } from "../page/menu.js";
import { modelGroups } from "../page/modelmenu.js";
import { modelRows } from "../page/models.js";
import { tipAt, watchTips, within } from "../page/tips.js";
import { Watcher, element, fakeDom, press } from "./fakedom.js";

const groups = [
  { items: [{ label: "Your account" }, { label: "Toggle theme" }] },
  { label: "Language", items: [{ label: "English", note: "Inglês", on: true }, { label: "Português", note: "Portuguese" }] },
];

test("the menu's filter keeps the rows whose label or note holds the words, and drops the groups left empty", () => {
  assert.equal(filtered(groups, "  "), groups);
  assert.deepEqual(filtered(groups, "PORTUGUESE"), [{ label: "Language", items: [groups[1].items[1]] }]);
  assert.deepEqual(filtered(groups, "nothing"), []);
});

test("the menu's filter also reads the text beside a row, such as a task's key", () => {
  const tasks = [{ items: [{ label: "Fix the cent", side: "CHK-215" }, { label: "Saved cards", side: "CHK-212" }] }];
  assert.deepEqual(filtered(tasks, "chk-215"), [{ items: [tasks[0].items[0]] }]);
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

test("a menu may line up with its button's right edge, below or above it", () => {
  const room = { width: 1000, height: 800 };
  const size = { width: 240, height: 300 };
  assert.deepEqual(placed({ left: 600, right: 624, top: 100, bottom: 124 }, size, room, "bottom-end"), { left: 384, top: 130, origin: "top right" });
  assert.deepEqual(placed({ left: 600, right: 624, top: 700, bottom: 724 }, size, room, "top-end"), { left: 384, top: 394, origin: "bottom right" });
  assert.equal(placed({ left: 10, right: 34, top: 100, bottom: 124 }, size, room, "bottom-end").left, 8);
});

test("a digit picks the row of that number while nothing is typed, and only a row that exists", () => {
  assert.equal(numbered("0", 5, ""), 0);
  assert.equal(numbered("4", 5, ""), 4);
  assert.equal(numbered("5", 5, ""), -1);
  assert.equal(numbered("2", 5, "an"), -1);
  assert.equal(numbered("a", 5, ""), -1);
});

test("the keys steer a menu, a filtered menu and a list beside a field each in their own way", () => {
  assert.deepEqual(steered("ArrowDown", 0, 3, "field"), { at: 1 });
  assert.deepEqual(steered("Home", 2, 3, "menu"), { at: 0 });
  assert.equal(steered("Home", 2, 3, "search"), null);
  assert.equal(steered("Home", 2, 3, "field"), null);
  assert.deepEqual(steered(" ", 1, 3, "menu"), { pick: 1 });
  assert.equal(steered(" ", 1, 3, "search"), null);
  assert.deepEqual(steered("Tab", 1, 3, "menu"), { close: true });
  assert.deepEqual(steered("Tab", 1, 3, "field"), { pick: 1 });
  assert.deepEqual(steered("Enter", 2, 3, "field"), { pick: 2 });
  assert.equal(steered("Enter", -1, 0, "field"), null);
  assert.deepEqual(steered("Escape", 0, 3, "field"), { close: true });
  assert.equal(steered("x", 0, 3, "field"), null);
});

test("a list beside a field draws its rows while the field keeps the focus and takes the keys it forwards", () => {
  const body = fakeDom();
  const field = element("textarea");
  body.append(field);
  field.focus();
  const picked = [];
  let escaped = 0;
  const menu = attachMenu({ field, label: "Suggestions", side: "top", fit: true, onEscape: () => escaped++ });
  const items = ["alpha", "beta", "gamma"].map((label) => ({ label, run: () => picked.push(label) }));
  menu.show([{ label: "Agents", items }]);
  assert.equal(menu.open(), true);
  assert.equal(document.activeElement, field);
  assert.equal(field.getAttribute("aria-expanded"), "true");
  assert.equal(body.querySelectorAll(".sel-row").length, 3);
  const hot = () => body.querySelector(`#${field.getAttribute("aria-activedescendant")}`)?.textContent;
  assert.equal(hot(), "alpha");
  assert.equal(menu.key(press(element(), "ArrowUp")), true);
  assert.equal(hot(), "gamma");
  assert.equal(menu.key(press(element(), "a")), false);
  const enter = press(element(), "Enter");
  assert.equal(menu.key(enter), true);
  assert.equal(enter.defaultPrevented, true);
  assert.deepEqual(picked, ["gamma"]);
  menu.key(press(element(), "Escape"));
  assert.equal(escaped, 1);
  menu.show([{ items }], 1);
  assert.equal(menu.at(), 1);
  menu.hide();
  assert.equal(menu.open(), false);
  assert.equal(field.getAttribute("aria-expanded"), "false");
  assert.equal(menu.key(press(element(), "ArrowDown")), false);
  assert.equal(document.activeElement, field);
});

test("a filtered menu shows its key in the field, numbers its rows, ticks the current one and picks by digit", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  const picked = [];
  const items = ["No priority", "Urgent", "High"].map((label, at) => ({ label, on: at === 1, run: () => picked.push(label) }));
  openMenu({ anchor, label: "Change priority", search: true, keycap: "P", numbers: true, instant: true, side: "bottom-end", groups: [{ items }] });
  const box = body.querySelector(".sel");
  assert.ok(box.matches(".now"));
  assert.equal(box.querySelector(".sel-key").textContent, "P");
  assert.deepEqual(box.querySelectorAll(".sel-num").map((each) => each.textContent), ["0", "1", "2"]);
  assert.equal(box.querySelectorAll(".sel-tick").length, 1);
  assert.equal(anchor.getAttribute("aria-expanded"), "true");
  press(box, "2");
  assert.deepEqual(picked, ["High"]);
  assert.equal(box.isConnected, false);
  assert.equal(document.activeElement, anchor);
});

test("a menu goes with the screen it belongs to when the browser goes back, and leaves the focus alone", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  openMenu({ anchor, label: "Merge method", groups });
  const box = body.querySelector(".sel");
  window.dispatchEvent(new Event("popstate"));
  assert.equal(box.isConnected, false);
  assert.equal(anchor.getAttribute("aria-expanded"), "false");
  assert.notEqual(document.activeElement, anchor);
});

test("the models of each provider sit under one heading with its logo, and searching a provider keeps its models", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  const picked = [];
  const rows = modelRows(["claude:claude-opus-5-5", "claude:claude-sonnet-5", "openai:gpt-6"], "claude:claude-sonnet-5", "");
  const groups = modelGroups(rows, (value) => picked.push(value));
  openMenu({ anchor, label: "Model", groups });
  const headings = body.querySelectorAll(".sel-group");
  assert.deepEqual(headings.map((each) => each.textContent), ["Claude", "ChatGPT"]);
  assert.ok(headings.every((each) => each.children[0].tagName === "SVG"));
  assert.deepEqual(body.querySelectorAll(".sel-row").map((each) => each.textContent), ["Opus 5.5", "Sonnet 5", "gpt-6"]);
  assert.equal(body.querySelectorAll(".sel-note").length, 0);
  assert.deepEqual(filtered(groups, "chatgpt").map((group) => group.items.map((item) => item.label)), [["gpt-6"]]);
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(picked, ["claude:claude-sonnet-5"]);
});

test("a tooltip near an edge of the window moves back inside it, on every side", () => {
  const room = { width: 1280, height: 800 };
  assert.deepEqual(within({ left: 1200, right: 1300, top: 40, bottom: 64 }, room), { x: -28, y: 0 });
  assert.deepEqual(within({ left: -30, right: 60, top: 40, bottom: 64 }, room), { x: 38, y: 0 });
  assert.deepEqual(within({ left: 100, right: 200, top: -10, bottom: 14 }, room), { x: 0, y: 18 });
  assert.deepEqual(within({ left: 100, right: 200, top: 790, bottom: 814 }, room), { x: 0, y: -22 });
  assert.deepEqual(within({ left: 100, right: 200, top: 40, bottom: 64 }, room), { x: 0, y: 0 });
});

test("a tooltip goes when its target leaves the page, when the page scrolls and when the address changes", (context) => {
  context.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  const body = fakeDom();
  const target = element();
  target.dataset.tip = "Assign";
  body.append(target);
  watchTips(body);
  const tips = () => body.querySelectorAll(".tip").length;
  const hover = () => {
    const event = new Event("pointerover");
    Object.defineProperty(event, "target", { value: { closest: () => target } });
    body.dispatchEvent(event);
    context.mock.timers.tick(400);
  };
  for (const name of ["scroll", "popstate", "hashchange"]) {
    hover();
    assert.equal(tips(), 1);
    window.dispatchEvent(new Event(name));
    assert.equal(tips(), 0);
  }
  hover();
  target.remove();
  Watcher.changed();
  assert.equal(tips(), 0);
  context.mock.timers.tick(1000);
  hover();
  assert.equal(tips(), 0);
});
