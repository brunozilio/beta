import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.ResizeObserver = class {
  observe() {}
};
const app = `data:text/javascript,${encodeURIComponent("export const state = { may: {}, sent: [], drawing: null }; export const mayOn = () => state.may || {}; export const render = () => {}; export const attempt = (work) => Promise.resolve().then(work); export const api = async (method, path, body) => { if (method === 'GET') return state.drawing; state.sent.push(body); return null; };")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { state } = await import(app);
const { composed, drawingKey, drawingOf, drawingOpen, drawingView } = await import("../page/drawing.js");
const { questionOf } = await import("../page/asking.js");
const settle = () => new Promise((done) => setTimeout(done, 5));

const DRAWING = {
  screen: "<main>{{Filter}}{{List}}</main>",
  decisions: [
    { name: "List", options: [{ name: "Table", html: "<table>" }, { name: "By day", html: "<ol>" }] },
    { name: "Filter", options: [{ name: "Tabs", html: "<nav>" }, { name: "Search", html: "<b>" }] },
  ],
};
let count = 0;

function carded(picks, more = {}, column = "planning") {
  count += 1;
  const input = { drawing: `${count}.json`, width: 1280, height: 800, picks, decisions: DRAWING.decisions.map(({ name, options }) => ({ name, options: options.map((option) => option.name) })), ...more.input };
  const item = { id: `d${count}`, kind: "tool", name: "DrawScreen", status: "running", ...more, input };
  return { card: { id: "c", column, items: [item] }, item };
}

async function drawn(card, item, again = new Set()) {
  state.drawing = DRAWING;
  drawingView(card, item, { again });
  await settle();
  return drawingView(card, item, { again });
}

const pages = (view) => view.querySelectorAll(".preview").map(({ children: [frame] }) => frame.getAttribute("srcdoc").split("<body>")[1]);

test("an option is drawn with what was picked and the first of what is still open", () => {
  assert.equal(composed(DRAWING, [1, null]), "<main><nav><ol></main>");
  assert.equal(composed(DRAWING, [1, 1]), "<main><b><ol></main>");
});

test("one decision shows at a time, the picked ones are a line and the last pick shows the whole screen", async () => {
  state.may = { approve: true, drive: true };
  const first = carded([null, null]);
  const start = await drawn(first.card, first.item);
  assert.deepEqual(start.querySelectorAll(".draw-opt").map((each) => each.textContent), ["ATable", "BBy day"]);
  assert.deepEqual(pages(start), ["<main><nav><table></main>", "<main><nav><ol></main>"]);
  assert.equal(questionOf(first.card, { drawing: first.item.id, questions: [{ text: "List" }] }), "List");
  const next = carded([1, null]);
  const view = await drawn(next.card, next.item);
  assert.deepEqual(view.querySelectorAll(".draw-done").map((each) => each.textContent), ["ListBy day"]);
  assert.deepEqual(pages(view), ["<main><nav><ol></main>", "<main><b><ol></main>"]);
  assert.equal(questionOf(next.card, { drawing: next.item.id, questions: [{ text: "List" }] }), "Filter");
  const last = carded([1, 1]);
  const whole = await drawn(last.card, last.item);
  assert.equal(whole.querySelectorAll(".draw-opt").length, 0);
  assert.deepEqual(pages(whole), ["<main><b><ol></main>"]);
  assert.ok(whole.querySelector(".draw-whole").getAttribute("aria-label"));
});

test("a picked line opens again, holds the plan while it is open and is only text once the work began", async () => {
  const { card, item } = carded([0, 1], { status: "done", ok: true });
  const again = new Set();
  assert.equal(drawingOpen(card, again), false);
  const view = await drawn(card, item, again);
  view.querySelectorAll(".draw-done")[0].dispatchEvent(new Event("click"));
  assert.equal(drawingOpen(card, again), true);
  const reopened = await drawn(card, item, again);
  assert.equal(reopened.querySelectorAll(".draw-opt")[0].getAttribute("aria-pressed"), "true");
  card.column = "working";
  assert.equal(drawingOpen(card, again), false);
  const built = await drawn(card, item, again);
  assert.deepEqual(built.querySelectorAll(".draw-done").map((each) => each.tagName), ["P", "P"]);
});

test("a letter picks the option it names and nothing else", async () => {
  const { card, item } = carded([null, 0]);
  state.sent = [];
  assert.equal(drawingKey(card, "c", new Set()), false);
  assert.equal(drawingKey(card, "x", new Set()), false);
  assert.equal(drawingKey(card, "b", new Set()), true);
  await settle();
  assert.deepEqual(state.sent, [{ item: item.id, decision: 0, option: 1 }]);
  state.may = { approve: false, drive: false };
  assert.equal(drawingKey(card, "a", new Set()), false);
  state.may = { approve: true, drive: true };
});

test("the last drawing stands, one the tool refused does not, and one put aside asks nothing more", async () => {
  const { card, item } = carded([null, null]);
  const refused = carded([null, null], { status: "failed", ok: false }).item;
  card.items.push(refused);
  assert.equal(drawingOf(card), item);
  const aside = carded([1, null], { status: "done", ok: true, input: { left: true } });
  assert.equal(drawingOpen(aside.card, new Set()), false);
  const view = await drawn(aside.card, aside.item);
  assert.equal(view.querySelectorAll(".draw-opt, .draw-whole").length, 0);
  assert.equal(view.querySelectorAll(".draw-done").length, 1);
});

test("a decision holds the plan only while its question waits for an answer", () => {
  const { card, item } = carded([null, 0]);
  const ask = { id: "q", kind: "ask", ask: "question", status: "pending", drawing: item.id };
  card.items.push(ask);
  assert.equal(drawingOpen(card, new Set()), true);
  ask.status = "expired";
  assert.equal(drawingOpen(card, new Set()), false);
});
