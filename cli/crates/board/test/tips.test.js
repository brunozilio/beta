import assert from "node:assert/strict";
import { test } from "node:test";
import { cutAt, rowOf } from "../page/cuttip.js";
import { watchTips } from "../page/tips.js";
import { element, fakeDom, press } from "./fakedom.js";

const ROOM = { width: 1280, height: 800 };
const SIZE = { width: 300, height: 100 };

function fire(on, name, target, more = {}) {
  const event = new Event(name, { cancelable: true });
  Object.defineProperty(event, "target", { value: target });
  on.dispatchEvent(Object.assign(event, more));
  return event;
}

function cutText(body, words) {
  const node = element("span");
  node.text = words;
  node.scrollWidth = 900;
  node.scrollHeight = 20;
  node.clientHeight = 20;
  node.matches = (selector) => selector === ":focus-visible" || Object.getPrototypeOf(node).matches.call(node, selector);
  body.append(node);
  return node;
}

function setUp(context) {
  context.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  const body = fakeDom();
  globalThis.document.documentElement = { dataset: {} };
  globalThis.getComputedStyle = () => ({ textOverflow: "ellipsis", webkitLineClamp: "none", fontFamily: "mono" });
  context.after(() => delete globalThis.getComputedStyle);
  watchTips(body);
  context.mock.timers.tick(1000);
  const over = (target) => fire(body, "pointerover", target, { clientX: 150 });
  return { body, over, tick: (time) => context.mock.timers.tick(time), tip: () => body.querySelector(".tip") };
}

test("a cut text opens under its row at the pointer, inside the window, and above when there is more room there", () => {
  const row = { left: 100, top: 300, bottom: 336 };
  assert.deepEqual(cutAt(row, 700, SIZE, ROOM), { left: 676, up: false, free: 456 });
  assert.equal(cutAt(row, 105, SIZE, ROOM).left, 100);
  assert.equal(cutAt(row, null, SIZE, ROOM).left, 100);
  assert.equal(cutAt(row, 1270, SIZE, ROOM).left, 972);
  assert.deepEqual(cutAt({ left: 100, top: 740, bottom: 776 }, 200, SIZE, ROOM), { left: 176, up: true, free: 732 });
  assert.equal(cutAt(row, 200, SIZE, ROOM, true).up, true);
  assert.equal(cutAt({ left: 100, top: 60, bottom: 96 }, 200, SIZE, ROOM, true).up, false);
});

test("the row of a cut text takes in what is beside it and never the card or list that holds the row", () => {
  const boxed = (top, bottom, parentElement = null) => ({ parentElement, getBoundingClientRect: () => ({ left: 10, right: 90, top, bottom }) });
  const list = boxed(0, 600);
  const row = boxed(100, 136, list);
  assert.deepEqual(rowOf(boxed(108, 128, row), null), { left: 10, top: 100, bottom: 136 });
  assert.deepEqual(rowOf(boxed(108, 128, list), null), { left: 10, top: 108, bottom: 128 });
});

test("the text said whole stays while the pointer is over it and closes soon after it leaves both", (context) => {
  const { body, over, tick, tip } = setUp(context);
  const text = cutText(body, "a long command");
  const away = element("p");
  body.append(away);
  over(text);
  tick(400);
  const shown = tip();
  over(away);
  tick(100);
  over(shown);
  tick(5000);
  assert.equal(tip(), shown);
  fire(window, "scroll", document);
  assert.equal(tip(), shown);
  over(away);
  tick(149);
  assert.equal(tip(), shown);
  tick(1);
  assert.equal(tip(), null);
  over(text);
  tick(400);
  fire(window, "scroll", document);
  assert.equal(tip(), null);
});

test("a neighbouring cut text waits its turn instead of flashing", (context) => {
  const { body, over, tick, tip } = setUp(context);
  const [first, second] = [cutText(body, "first text"), cutText(body, "second text")];
  over(first);
  tick(400);
  over(second);
  assert.match(tip().textContent, /first/);
  tick(150);
  assert.equal(tip(), null);
  tick(249);
  assert.equal(tip(), null);
  tick(1);
  assert.match(tip().textContent, /second/);
});

test("the copy button copies the text exactly, and a press in the tooltip reaches nothing else", async (context) => {
  const { body, over, tick, tip } = setUp(context);
  const copied = [];
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { clipboard: { writeText: async (text) => copied.push(text) } } });
  const text = cutText(body, "short");
  text.dataset.full = "  git log \\\n  --oneline\n";
  over(text);
  tick(400);
  let heard = 0;
  window.addEventListener("pointerdown", () => (heard += 1), true);
  fire(window, "pointerdown", tip().querySelector(".copy"));
  assert.equal(heard, 0);
  const copy = tip().querySelector(".copy");
  copy.matches = () => false;
  copy.click();
  assert.deepEqual(copied, ["  git log \\\n  --oneline\n"]);
  assert.ok(copy.classList.contains("done"));
});

test("a plain name is neither held by the pointer nor copied", (context) => {
  const { body, over, tick, tip } = setUp(context);
  const button = element();
  button.dataset.tip = "Assign";
  button.closest = (selector) => (selector === "[data-tip]" ? button : null);
  globalThis.getComputedStyle = () => ({ textOverflow: "clip", webkitLineClamp: "none", fontFamily: "" });
  body.append(button);
  over(button);
  tick(400);
  assert.equal(tip().querySelector(".copy"), null);
  over(tip());
  assert.equal(tip(), null);
});

test("Tab reaches the copy button of a tooltip that came by focus, and Escape gives the focus back", (context) => {
  const { body, tick, tip } = setUp(context);
  const text = cutText(body, "a long command");
  text.focus();
  fire(body, "focusin", text);
  fire(window, "scroll", document);
  tick(400);
  assert.ok(tip());
  assert.ok(press(window, "Tab").defaultPrevented);
  assert.equal(document.activeElement, tip().querySelector(".copy"));
  assert.ok(press(window, "Escape").defaultPrevented);
  assert.equal(document.activeElement, text);
  assert.equal(tip(), null);
});
