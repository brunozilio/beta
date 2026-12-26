import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { Watcher, fakeDom, press } from "./fakedom.js";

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
  assert.equal(reopened.querySelectorAll(".draw-pick")[0].getAttribute("aria-pressed"), "true");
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

const boxed = () => document.body.querySelector(".rv-box");

async function opened(picks, more) {
  state.sent = [];
  const { card, item } = carded(picks, more);
  const view = await drawn(card, item);
  view.querySelector(".draw-see").click();
  return { item, view, box: boxed() };
}

test("the picture opens every option side by side and only the name picks", async () => {
  const { item, view, box } = await opened([1, null]);
  assert.deepEqual(pages(box), ["<main><nav><ol></main>", "<main><b><ol></main>"]);
  assert.deepEqual(box.querySelectorAll(".draw-pick").map((each) => each.textContent), ["ATabs", "BSearch"]);
  await settle();
  assert.deepEqual(state.sent, []);
  box.querySelectorAll(".draw-pick")[1].click();
  await settle();
  assert.equal(boxed(), null);
  assert.deepEqual(state.sent, [{ item: item.id, decision: 1, option: 1 }]);
  view.querySelectorAll(".draw-pick")[0].click();
  await settle();
  assert.deepEqual(state.sent[1], { item: item.id, decision: 1, option: 0 });
});

test("in the open pictures a letter picks, the others stay there and closing picks nothing", async () => {
  const { box } = await opened([null, 0]);
  const stopped = [];
  const others = ["j", "c", "Enter", "ArrowLeft", "ArrowRight"];
  for (const key of others) {
    const event = Object.assign(new Event("keydown", { cancelable: true }), { key, stopPropagation: () => stopped.push(key) });
    window.dispatchEvent(event);
    assert.equal(event.defaultPrevented, false);
  }
  assert.deepEqual(stopped, others);
  assert.equal(boxed(), box);
  press(window, "Escape");
  assert.equal(boxed(), null);
  const backdrop = await opened([null, 0]);
  backdrop.box.dispatchEvent(new Event("pointerdown"));
  assert.equal(boxed(), null);
  await settle();
  assert.deepEqual(state.sent, []);
  const lettered = await opened([null, 0]);
  assert.equal(press(window, "B").defaultPrevented, true);
  assert.equal(boxed(), null);
  await settle();
  assert.deepEqual(state.sent, [{ item: lettered.item.id, decision: 0, option: 1 }]);
});

test("one of the open pictures fills the box and goes back beside the others", async () => {
  const { box } = await opened([null, null]);
  const hidden = () => box.querySelectorAll(".draw-opt").map((each) => each.hasAttribute("hidden"));
  const second = box.querySelectorAll(".draw-see")[1];
  assert.equal(second.getAttribute("aria-label"), "Open By day larger");
  second.click();
  assert.deepEqual(hidden(), [true, false]);
  assert.equal(second.getAttribute("aria-label"), "Back to all options");
  second.click();
  assert.deepEqual(hidden(), [false, false]);
  assert.equal(second.getAttribute("aria-label"), "Open By day larger");
  press(window, "Escape");
});

const [WIDE, PHONE] = readFileSync(new URL("../page/drawing.css", import.meta.url), "utf8").split("@media (max-width: 700px)");

function tracksOf(columns) {
  let depth = 0;
  const cut = (letter) => {
    depth += (letter === "(") - (letter === ")");
    return letter === " " && !depth ? "\n" : letter;
  };
  return [...columns].map(cut).join("").split("\n");
}

function pictureWidth(panel, [across, tall]) {
  const one = panel.classList.contains("one");
  const sheets = across > 700 ? [WIDE] : [PHONE, WIDE];
  const rules = [...(one ? [".rv-box-panel.draw-side.one"] : []), ".rv-box-panel.draw-side"];
  const blocks = rules.flatMap((rule) => sheets.map((css) => css.split("\n").find((line) => line.trim().startsWith(`${rule} {`)) || ""));
  const styled = (property) => blocks.map((block) => block.match(new RegExp(`[ ;]${property}: ([^;]+);`))?.[1]).find(Boolean);
  const known = { "--count": panel.style["--count"], "--ratio": panel.style["--ratio"], "--own": panel.style["--own"] };
  const pixels = (text, whole) => {
    const sum = text
      .replace(/var\((--\w+)\)/g, (_all, name) => `(${known[name]})`)
      .replace(/100dvh/g, tall)
      .replace(/([\d.]+)%/g, (_all, share) => `(${(share * whole) / 100})`)
      .replace(/([\d.]+)px/g, "$1")
      .replace(/\b(min|max)\(/g, "Math.$1(");
    return new Function(`return ${sum}`)();
  };
  assert.equal(styled("display"), "grid");
  const room = across - 48;
  known["--most"] = pixels(styled("--most"), room);
  const inside = pixels(styled("width"), room) - 8;
  const columns = tracksOf(styled("grid-template-columns").replace(/^repeat\((.+?), (.+)\)$/, (_all, times, track) => Array(pixels(times)).fill(track).join(" ")));
  const shares = columns.map((track) => Number(track.match(/([\d.]+)fr/)?.[1] || 0));
  const fixed = columns.map((track, at) => (shares[at] ? 0 : pixels(track, inside)));
  const total = (figures) => figures.reduce((sum, each) => sum + each, 0);
  if (!shares[0]) return fixed[0];
  return ((inside - total(fixed) - pixels(styled("gap"), inside) * (columns.length - 1)) * shares[0]) / total(shares);
}

test("an open picture grows for real, tall or wide, on a computer and on a phone, and goes back to its size", async () => {
  for (const [width, height] of [[400, 800], [390, 844], [1280, 540]]) {
    const { box } = await opened([null, null], { input: { width, height } });
    const panel = box.querySelector(".draw-side");
    const see = box.querySelector(".draw-see");
    for (const screen of [[1920, 1080], [1440, 900], [390, 844], [390, 700]]) {
      const label = `${width}x${height} on ${screen.join("x")}`;
      const before = pictureWidth(panel, screen);
      see.click();
      const grown = pictureWidth(panel, screen);
      assert.ok(grown >= before * 1.5, `${label}: ${before} to ${grown}`);
      see.click();
      assert.equal(pictureWidth(panel, screen), before, label);
    }
    press(window, "Escape");
  }
});

test("the open pictures stand at the start of the one that was clicked, when it opens, grows and goes back", async (t) => {
  const { view } = await opened([null, null]);
  press(window, "Escape");
  const reached = [];
  t.mock.method(Object.getPrototypeOf(document.body), "scrollIntoView", function (how) {
    reached.push([this, how]);
  });
  view.querySelectorAll(".draw-see")[1].click();
  const second = boxed().querySelectorAll(".draw-opt")[1];
  second.querySelector(".draw-see").click();
  second.querySelector(".draw-see").click();
  assert.deepEqual(reached.map(([each]) => each === second), [true, true, true]);
  assert.deepEqual(reached.map(([, how]) => how), Array(3).fill({ block: "start", inline: "start" }));
  press(window, "Escape");
});

test("the open pictures close when their screen is left, and their letters pick nothing after it", async () => {
  for (const name of ["popstate", "board-mount"]) {
    await opened([null, null]);
    window.dispatchEvent(new Event(name));
    assert.equal(boxed(), null, name);
    assert.equal(press(window, "a").defaultPrevented, false, name);
    await settle();
    assert.deepEqual(state.sent, [], name);
  }
});

test("the open pictures close when an earlier pick or who may pick changes, and stay over the same screen drawn again", async () => {
  const again = new Set();
  const { card, item } = carded([0, null]);
  const other = { ...item, input: { ...item.input, picks: [1, null] } };
  const mine = { approve: true, drive: true };
  const theirs = { approve: false, drive: false };
  for (const [label, next, may, stays] of [["same", item, mine, true], ["pick", other, mine, false], ["owner", item, theirs, false]]) {
    state.sent = [];
    const before = await drawn(card, item, again);
    document.body.append(before);
    before.querySelector(".draw-see").click();
    state.may = may;
    const after = drawingView({ ...card, items: [next] }, next, { again });
    before.replaceWith(after);
    Watcher.changed();
    assert.equal(Boolean(boxed()), stays, label);
    state.may = mine;
    press(window, stays ? "Escape" : "a");
    await settle();
    assert.deepEqual(state.sent, [], label);
    after.remove();
  }
});

test("pictures opened while a pick is on its way are only for looking", async () => {
  state.sent = [];
  const { card, item } = carded([null, null]);
  const view = await drawn(card, item);
  view.querySelectorAll(".draw-pick")[0].click();
  view.querySelector(".draw-see").click();
  assert.ok(boxed().querySelectorAll(".draw-pick").every((each) => each.hasAttribute("disabled")));
  press(window, "b");
  assert.ok(boxed());
  await settle();
  assert.deepEqual(state.sent, [{ item: item.id, decision: 0, option: 0 }]);
  press(window, "Escape");
});

test("who may not pick still sees the pictures larger, and one still loading does not open", async () => {
  state.may = { approve: false, drive: false };
  const { view, box } = await opened([null, null]);
  assert.ok(view.querySelectorAll(".draw-pick").every((each) => each.hasAttribute("disabled")));
  assert.ok(box.querySelectorAll(".draw-pick").every((each) => each.hasAttribute("disabled")));
  press(window, "a");
  assert.equal(boxed(), box);
  press(window, "Escape");
  await settle();
  assert.deepEqual(state.sent, []);
  state.may = { approve: true, drive: true };
  const { card, item } = carded([null, null]);
  const loading = drawingView(card, item, { again: new Set() });
  assert.ok(loading.querySelectorAll(".draw-see").every((each) => each.hasAttribute("disabled")));
  await settle();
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

test("a prototype shows the picture of each mix, and one that failed is no drawing", async () => {
  state.may = { approve: true, drive: true };
  const { card, item } = carded([1, null], { name: "Prototype" });
  const shots = ["a.png", "b.png", "c.png", "d.png"];
  state.drawing = { shots, decisions: DRAWING.decisions };
  const again = new Set();
  drawingView(card, item, { again });
  await settle();
  const view = drawingView(card, item, { again });
  const names = view.querySelectorAll(".draw-shot").map((each) => new URL(each.getAttribute("src"), "http://b").searchParams.get("name"));
  assert.deepEqual(names, ["c.png", "d.png"]);
  assert.ok(view.querySelectorAll(".preview").every(({ children: [each] }) => each.tagName === "IMG"));
  assert.equal(drawingOf({ items: [{ ...item, input: { action: "show" } }] }), null);
});
