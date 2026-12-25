import { readFileSync, readdirSync } from "node:fs";
import assert from "node:assert/strict";
import { test } from "node:test";
import { attachMenu, filtered, firstAt, hiding, moved, numbered, openMenu, placed, steered, widened } from "../page/menu.js";
import { modelGroups } from "../page/modelmenu.js";
import { modelRows } from "../page/models.js";
import { cutBy, cutsOf, tipAt, watchTips, within } from "../page/tips.js";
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

const at = ({ left, top, origin }) => ({ left, top, origin });

test("the menu opens above its button when asked or when there is no room below, and stays inside the window", () => {
  const room = { width: 1000, height: 800 };
  const size = { width: 240, height: 300 };
  assert.deepEqual(at(placed({ left: 10, top: 100, bottom: 136 }, size, room, "bottom")), { left: 10, top: 142, origin: "top left" });
  assert.deepEqual(at(placed({ left: 10, top: 740, bottom: 776 }, size, room, "top")), { left: 10, top: 434, origin: "bottom left" });
  assert.equal(placed({ left: 10, top: 700, bottom: 736 }, size, room).origin, "bottom left");
  assert.equal(placed({ left: 900, top: 10, bottom: 40 }, size, room, "bottom").left, 752);
});

test("a menu asked for one side takes the other when only that one holds it", () => {
  const room = { width: 1000, height: 800 };
  const size = { width: 240, height: 300 };
  assert.equal(placed({ left: 2, top: 20, bottom: 50 }, size, room, "top").top, 56);
  assert.equal(placed({ left: 2, top: 700, bottom: 736 }, size, room, "bottom").top, 394);
});

test("a menu with no room for its height on either side is cut to the larger one and never leaves the window", () => {
  const room = { width: 390, height: 500 };
  const spot = placed({ left: 16, right: 60, top: 200, bottom: 240 }, { width: 374, height: 372 }, room, "bottom");
  assert.deepEqual([spot.top, spot.free, spot.bottom], [246, 246, 8]);
  const short = placed({ left: 16, right: 60, top: 100, bottom: 144 }, { width: 374, height: 372 }, { width: 390, height: 260 }, "bottom");
  assert.deepEqual([short.top, short.free, short.bottom], [52, 200, 8]);
});

test("a menu above its button hangs from its foot, so filtering it leaves no gap", () => {
  const spot = placed({ left: 10, top: 740, bottom: 776 }, { width: 240, height: 300 }, { width: 1000, height: 800 }, "top");
  assert.equal(spot.up, true);
  assert.equal(spot.bottom, 66);
});

test("a menu is as wide as its content between a least and a most, never wider than the window", () => {
  const room = { width: 1440 };
  assert.equal(widened(90, room), 240);
  assert.equal(widened(281.2, room), 282);
  assert.equal(widened(900, room), 440);
  assert.equal(widened(90, room, 320), 320);
  assert.equal(widened(900, { width: 390 }), 374);
});

test("a list says on which sides it has more rows than it shows", () => {
  assert.deepEqual(hiding(0, 300, 300), { above: false, below: false });
  assert.deepEqual(hiding(0, 300, 620), { above: false, below: true });
  assert.deepEqual(hiding(100, 300, 620), { above: true, below: true });
  assert.deepEqual(hiding(319.5, 300, 620), { above: true, below: false });
});

test("a menu may line up with its button's right edge, below or above it", () => {
  const room = { width: 1000, height: 800 };
  const size = { width: 240, height: 300 };
  assert.deepEqual(at(placed({ left: 600, right: 624, top: 100, bottom: 124 }, size, room, "bottom-end")), { left: 384, top: 130, origin: "top right" });
  assert.deepEqual(at(placed({ left: 600, right: 624, top: 700, bottom: 724 }, size, room, "top-end")), { left: 384, top: 394, origin: "bottom right" });
  assert.equal(placed({ left: 10, right: 34, top: 100, bottom: 124 }, size, room, "bottom-end").left, 8);
});

test("a digit picks the row of that number while nothing is typed, and only a row that exists", () => {
  assert.equal(numbered("0", 5, ""), 0);
  assert.equal(numbered("4", 5, ""), 4);
  assert.equal(numbered("5", 5, ""), -1);
  assert.equal(numbered("2", 5, "an"), -1);
  assert.equal(numbered("a", 5, ""), -1);
  assert.deepEqual(["0", "1", "4", "5"].map((key) => numbered(key, 4, "", 1)), [-1, 0, 3, -1]);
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
  const items = ["Shop", "Website", "Billing"].map((label, at) => ({ label, on: at === 1, run: () => picked.push(label) }));
  openMenu({ anchor, label: "Squads", search: true, keycap: "P", numbers: true, instant: true, side: "bottom-end", groups: [{ items }] });
  const box = body.querySelector(".sel");
  assert.ok(box.matches(".now"));
  assert.equal(box.querySelector(".sel-key").textContent, "P");
  assert.deepEqual(box.querySelectorAll(".sel-num").map((each) => each.textContent), ["0", "1", "2"]);
  assert.equal(box.querySelectorAll(".sel-tick").length, 1);
  assert.equal(anchor.getAttribute("aria-expanded"), "true");
  press(box, "2");
  assert.deepEqual(picked, ["Billing"]);
  assert.equal(box.isConnected, false);
  assert.equal(document.activeElement, anchor);
});

test("a digit before the first row of a menu never falls into its empty filter, and is typed like any other after a word", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  const picked = [];
  const opened = (more) => {
    openMenu({ anchor, label: "Priority", search: true, numbers: true, groups: [{ items: ["Urgent", "High"].map((label) => ({ label, run: () => picked.push(label) })) }], ...more });
    return body.querySelector(".sel");
  };
  const box = opened({ first: 1 });
  assert.equal(press(box, "0").defaultPrevented, true);
  assert.equal(press(box, "3").defaultPrevented, false);
  const input = box.querySelector(".sel-input");
  input.value = "ur";
  input.dispatchEvent(new Event("input"));
  assert.equal(press(box, "0").defaultPrevented, false);
  input.value = "";
  input.dispatchEvent(new Event("input"));
  press(box, "1");
  assert.deepEqual(picked, ["Urgent"]);
  const squads = opened({});
  assert.equal(press(squads, "2").defaultPrevented, false);
  press(squads, "0");
  assert.deepEqual(picked, ["Urgent", "Urgent"]);
});

test("a filter never changes the width of its menu, and a row reached by the keys shows its whole text", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  openMenu({ anchor, label: "Send to", search: true, groups: [{ items: ["Short", "Another"].map((label) => ({ label, run() {} })) }] });
  const box = body.querySelector(".sel");
  const width = box.style.width;
  assert.match(width, /^[0-9]+px$/);
  const input = box.querySelector(".sel-input");
  input.value = "sho";
  input.dispatchEvent(new Event("input"));
  assert.equal(box.querySelectorAll(".sel-row").length, 1);
  assert.equal(box.style.width, width);
  input.value = "";
  input.dispatchEvent(new Event("input"));
  assert.equal(box.querySelectorAll(".whole").length, 0);
  press(box, "ArrowDown");
  assert.deepEqual(box.querySelectorAll(".whole").map((each) => each.textContent), ["Another"]);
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

test("the pointer never scrolls a list, and the keys bring their row into view by moving the list alone", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  openMenu({ anchor, label: "Model", groups: [{ items: ["One", "Two", "Three"].map((label) => ({ label, run() {} })) }] });
  const list = body.querySelector(".sel-list");
  const rows = body.querySelectorAll(".sel-row");
  list.scrollTop = 0;
  list.getBoundingClientRect = () => ({ top: 0, bottom: 40 });
  rows.forEach((row, index) => {
    row.getBoundingClientRect = () => ({ top: index * 30 - list.scrollTop, bottom: index * 30 + 30 - list.scrollTop });
    row.scrollIntoView = () => assert.fail("scrolling a row into view moves the page too");
  });
  const over = (row, pointerType) => row.dispatchEvent(Object.assign(new Event("pointermove"), { pointerType }));
  over(rows[2], "touch");
  assert.equal(rows[2].getAttribute("aria-selected"), "false");
  over(rows[2], "mouse");
  assert.equal(rows[2].getAttribute("aria-selected"), "true");
  assert.equal(list.scrollTop, 0);
  press(body.querySelector(".sel"), "End");
  assert.equal(list.scrollTop, 50);
  press(body.querySelector(".sel"), "Home");
  assert.equal(list.scrollTop, 0);
});

test("a row tapped in a menu that stays open keeps the focus of the list, so it does not scroll back up", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  openMenu({ anchor, label: "People", keep: true, groups: () => [{ items: ["Ana", "Bia", "Caio"].map((label) => ({ label, run() {} })) }] });
  body.querySelectorAll(".sel-row")[2].click();
  assert.deepEqual(body.querySelectorAll(".sel-row").map((row) => row.getAttribute("aria-selected")), ["false", "false", "true"]);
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
  context.mock.timers.tick(60);
  assert.equal(tips(), 0);
  context.mock.timers.tick(1000);
  hover();
  assert.equal(tips(), 0);
});

const CUT = { textOverflow: "ellipsis", webkitLineClamp: "none", fontFamily: "Figtree" };

function node(name, { style = {}, sizes = {}, control = false } = {}, ...children) {
  const made = { name, style, control, children, dataset: {}, childNodes: children, textContent: name, scrollWidth: 100, clientWidth: 100, scrollHeight: 20, clientHeight: 20, parentElement: null, ...sizes };
  const under = () => children.flatMap((child) => [child, ...child.querySelectorAll()]);
  made.querySelectorAll = under;
  made.contains = (other) => other === made || under().includes(other);
  made.closest = () => (made.control ? made : made.parentElement?.closest() || null);
  for (const child of children) child.parentElement = made;
  return made;
}

test("a tooltip holds when what it is about is drawn again", (context) => {
  context.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  const body = fakeDom();
  const drawn = () => {
    const target = element();
    target.dataset.tip = "Assign";
    body.append(target);
    const event = new Event("pointerover");
    Object.defineProperty(event, "target", { value: { closest: () => target } });
    body.dispatchEvent(event);
    return target;
  };
  watchTips(body);
  const first = drawn();
  context.mock.timers.tick(300);
  first.remove();
  const second = drawn();
  context.mock.timers.tick(100);
  assert.equal(body.querySelectorAll(".tip").length, 1);
  const tip = body.querySelector(".tip");
  second.remove();
  Watcher.changed();
  const third = drawn();
  context.mock.timers.tick(100);
  assert.equal(body.querySelector(".tip"), tip);
  third.remove();
  Watcher.changed();
  context.mock.timers.tick(60);
  assert.equal(body.querySelectorAll(".tip").length, 0);
});

test("only a text the page cuts is said whole, where it is cut or from the control that holds it", () => {
  globalThis.getComputedStyle = (each) => ({ textOverflow: "clip", webkitLineClamp: "none", fontFamily: "Figtree", ...each.style });
  const long = { scrollWidth: 140 };
  const name = node("name", { style: CUT, sizes: long });
  const side = node("side", { style: CUT });
  const plain = node("plain", { sizes: long });
  const row = node("row", { control: true }, name, side, plain);
  assert.deepEqual(cutsOf(name, null), { anchor: name, cuts: [name] });
  assert.deepEqual(cutsOf(side, null), { anchor: row, cuts: [name] });
  assert.deepEqual(cutsOf(row, null).cuts, [name]);
  assert.equal(cutBy(node("fits", { style: CUT })), false);
  assert.equal(cutBy(plain), false);
  assert.equal(cutBy(node("lines", { style: { webkitLineClamp: "2" }, sizes: { scrollHeight: 60 } })), true);
  const cover = node("cover", { control: true });
  const card = node("card", { control: true }, cover, node("title", { style: CUT, sizes: long }));
  assert.equal(cutsOf(cover, null).anchor, card);
  assert.equal(cutsOf(cover, null).cuts[0].name, "title");
  delete globalThis.getComputedStyle;
});

test("no class that cuts its text opts out of saying it whole", () => {
  const folder = new URL("../page/", import.meta.url);
  const sheets = readdirSync(folder).filter((name) => name.endsWith(".css"));
  const cutting = [];
  for (const sheet of sheets)
    for (const [, selectors, body] of readFileSync(new URL(sheet, folder), "utf8").matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const clamp = body.match(/-webkit-line-clamp:\s*(\w+)/)?.[1];
      if (!/text-overflow:\s*ellipsis/.test(body) && (!clamp || clamp === "none")) continue;
      cutting.push(...selectors.split(",").map((each) => ({ selector: each.trim(), clamp })));
    }
  assert.ok(cutting.length > 50);
  globalThis.getComputedStyle = (each) => ({ textOverflow: "clip", webkitLineClamp: "none", fontFamily: "", ...each.style });
  const pages = readdirSync(folder).filter((name) => name.endsWith(".js")).map((name) => readFileSync(new URL(name, folder), "utf8")).join("\n");
  for (const { selector, clamp } of cutting.filter((each) => !each.selector.includes("::placeholder"))) {
    const cut = node(selector, { style: clamp ? { webkitLineClamp: clamp } : { textOverflow: "ellipsis" }, sizes: { scrollWidth: 200, scrollHeight: 90 } });
    const row = node("row", { control: true }, cut);
    assert.deepEqual(cutsOf(row, null).cuts, [cut], selector);
    for (const [, name] of selector.matchAll(/\.([\w-]+)/g)) assert.doesNotMatch(pages, new RegExp(`h\\(.[^{}\\s]*\\.${name}\\b[^{}]*\\{[^{}]*\\btitle:`), `${name} says its text twice`);
  }
  delete globalThis.getComputedStyle;
});
