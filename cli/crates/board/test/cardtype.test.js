import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
Object.assign(globalThis.document, { documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
globalThis.window.matchMedia = (query) => ({ matches: query.includes("reduced-motion"), addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
globalThis.requestAnimationFrame = () => 1;
globalThis.setInterval = () => 1;
globalThis.setTimeout = () => 1;
globalThis.EventSource = class {
  addEventListener() {}
  close() {}
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { cardProps } = await import("../page/cardprops.js");
const { mountBoard } = await import("../page/board.js");
const { TYPES, typeMarkup, typeOf, typeSaid } = await import("../page/cardview.js");
const { heardTask } = await import("../page/tasksync.js");

let sent = [];
let accepts = true;

function answers(url, options = {}) {
  sent.push([options.method, String(url).split("?")[0], options.body]);
  return Promise.resolve({ ok: accepts, status: accepts ? 200 : 500, headers: { get: () => null }, json: async () => ({}), text: async () => "{}" });
}

const card = (more = {}) => ({ id: "c", title: "Fix the form", column: "working", state: "idle", items: [], pull: null, updatedAt: Date.now() - 480000, owner: { id: "ana" }, ...more });
const settle = () => new Promise((done) => setImmediate(done));

function drawn(more, look = (tile) => tile, others = []) {
  state.cards = [card(more), ...others];
  const board = mountBoard(body);
  board.update();
  const found = look(body.querySelector(".card"));
  board.destroy();
  body.querySelector(".board").remove();
  return found;
}

beforeEach(() => {
  sent = [];
  accepts = true;
  globalThis.fetch = answers;
  Object.assign(state, { me: { id: "ana" }, may: { drive: true, approve: true }, people: [{ id: "ana" }] });
});

test("the three types have a name and a drawing of their own, and a card with none is a task", () => {
  assert.deepEqual(TYPES.map((each) => [each.id, each.label()]), [
    ["bug", "Bug"],
    ["feature", "Feature"],
    ["task", "Task"],
  ]);
  assert.equal(new Set(TYPES.map((each) => typeMarkup(each.id))).size, 3);
  for (const given of [undefined, "", "epic"]) assert.equal(typeOf({ taskType: given }), "task");
  assert.equal(typeSaid({ taskType: "bug", taskTypeBy: "agent" }), "Suggested type: Bug");
  assert.equal(typeSaid({ taskType: "bug", taskTypeBy: "hand" }), "Type: Bug");
  assert.equal(typeSaid({}), "Type: Task");
});

test("the type stands just before the priority, and who may not drive gets it with no menu", () => {
  const [type, priority] = cardProps(card({ taskType: "feature" }), () => {});
  assert.ok(type.matches(".card-type") && priority.matches(".card-prio"));
  assert.equal(type.tagName, "BUTTON");
  assert.ok(type.querySelector(".feature"));
  assert.equal(type.getAttribute("aria-label"), "Type: Feature");
  state.may = { drive: false };
  const [still] = cardProps(card({ taskType: "bug" }), () => {});
  assert.equal(still.tagName, "SPAN");
  assert.equal(still.getAttribute("aria-label"), "Type: Bug");
});

test("a card not told its priority yet shows no mark, and its menu still offers the four, numbered from one", async () => {
  state.cards = [card({ priority: "", priorityBy: "" })];
  const [, empty] = cardProps(state.cards[0], () => {});
  assert.equal(empty.querySelector(".prio"), null);
  assert.equal(empty.getAttribute("aria-label"), "Priority");
  body.append(empty);
  empty.click();
  const box = body.querySelector(".sel");
  assert.deepEqual(box.querySelectorAll(".sel-label").map((each) => each.textContent), ["Urgent", "High", "Medium", "Low"]);
  assert.deepEqual(box.querySelectorAll(".sel-num").map((each) => each.textContent), ["1", "2", "3", "4"]);
  assert.equal(box.querySelectorAll(".sel-tick").length, 0);
  const press = (key) => box.dispatchEvent(Object.assign(new Event("keydown"), { key }));
  press("0");
  assert.equal(box.isConnected, true);
  press("1");
  assert.equal(box.isConnected, false);
  empty.remove();
  await settle();
  assert.deepEqual(sent, [["PATCH", "/api/cards/c", '{"priority":"urgent"}']]);
  const [, told] = cardProps(state.cards[0], () => {});
  assert.ok(told.querySelector(".urgent"));
  state.may = { drive: false };
  const [, still] = cardProps(card({ priority: "" }), () => {});
  assert.equal(still.tagName, "SPAN");
  assert.equal(still.getAttribute("data-tip"), null);
  assert.equal(still.children.length, 0);
});

test("on a phone each control has a column as wide as itself, so no tap falls on its neighbour", () => {
  const phone = readFileSync(new URL("../page/phone.css", import.meta.url), "utf8");
  const [, type, priority] = phone.match(/^ {2}\.card \{ grid-template-columns: [^;]* (\d+)px (\d+)px;/m);
  const [, width, height, aside] = phone.match(/^ {2}\.card-prop \{ width: (\d+)px; height: (\d+)px; margin: -?\d+px (-?\d+)(?:px)?; \}/m);
  assert.deepEqual([type, priority, width, height, aside].map(Number), [44, 44, 44, 44, 0]);
  const acting = (sheet) => sheet.match(/^ *\.card:has\(> :is\(\.card-front, \.card-resume\)\) \{ grid-template-columns: minmax\(0, 1fr\) (\d+)px (\d+)px (\d+)px; \}/m).slice(1).map(Number);
  assert.deepEqual(acting(phone), [44, 44, 44]);
  assert.deepEqual(acting(readFileSync(new URL("../page/board.css", import.meta.url), "utf8")), [24, 24, 24]);
});

test("the buttons to move to the front and to resume stand before the type and the priority", () => {
  const lane = { name: "working", since: 1 };
  for (const [more, button] of [
    [{ state: "queued", lane: { ...lane, place: 2 } }, "card-front"],
    [{ session: "s" }, "card-resume"],
  ]) {
    drawn({ taskType: "bug", ...more }, (tile) => {
      const props = tile.children.filter((each) => each.matches(".card-prop"));
      assert.deepEqual(props.map((each) => each.className.split(" ")[1]), [button, "card-type", "card-prio"]);
    });
  }
});

const HIDES = /(?<![\w-])(?:opacity\s*:\s*(?:0+(?:\.0*)?|\.0+)%?\s*(?=[;!]|$)|visibility\s*:\s*(?:hidden|collapse)\b|display\s*:\s*none\b)/;
const hidingPriority = (sheet) => [...sheet.matchAll(/([^{}]*\.(?:card-)?prio(?![\w-])[^{}]*)\{([^{}]*)\}/g)].filter(([, , rules]) => HIDES.test(rules)).map(([rule]) => rule.trim());

test("a rule that hides the priority is told from one that shows it, with or without spaces", () => {
  for (const rules of ["display:none", "display : none;", "visibility:hidden", "visibility: collapse;", "opacity:0", "opacity: 0;", "opacity: 0.0 !important", "opacity: .0", "opacity: 0%", "color: red; opacity: 0; "])
    assert.equal(hidingPriority(`.card .prio.none {${rules}}`).length, 1, rules);
  for (const rules of ["display: grid", "visibility: visible", "opacity: 1", "opacity:0.5;", "opacity: .3", "transition: opacity 0s"])
    assert.deepEqual(hidingPriority(`.card-prio{${rules}}`), [], rules);
  assert.equal(hidingPriority("@media (hover: hover) { .card:not(:hover) .card-prio .prio.none { opacity: 0; } }").length, 1);
  assert.deepEqual(hidingPriority(".card-type { opacity: 0; }"), []);
});

test("a card always shows the mark of its priority beside the type, and keeps the place empty until it is told one", () => {
  for (const [priority, marks] of [["urgent", 1], ["high", 1], ["medium", 1], ["low", 1], ["", 0]]) {
    drawn({ priority }, (tile) => {
      const [type, prio] = tile.children.filter((each) => each.matches(".card-prop"));
      assert.ok(type.matches(".card-type") && prio.matches(".card-prio"));
      assert.equal(prio.querySelectorAll(".prio").length, marks, priority);
    });
  }
  for (const name of ["board", "phone"]) {
    const sheet = readFileSync(new URL(`../page/${name}.css`, import.meta.url), "utf8");
    assert.deepEqual(hidingPriority(sheet), [], `${name}.css`);
  }
});

test("a type that comes from the server redraws the card", () => {
  state.cards = [card()];
  const board = mountBoard(body);
  board.update();
  heard(card({ ...state.cards[0], taskType: "bug", taskTypeBy: "agent" }));
  board.update();
  assert.equal(body.querySelector(".card-type").getAttribute("aria-label"), "Suggested type: Bug");
  board.destroy();
  body.querySelector(".board").remove();
});

test("a card whose agent works shows the dots alone, and says the state only to a screen reader", () => {
  for (const [more, word] of [
    [{ state: "running" }, "Working"],
    [{ state: "running", making: "image" }, "Creating"],
  ]) {
    drawn(more, (tile) => {
      assert.equal(tile.querySelector(".card-meta").children.length, 0);
      assert.ok(tile.querySelector(".card-work"));
      assert.equal(tile.querySelector(".card-open").getAttribute("aria-label"), `Fix the form, ${word}`);
    });
  }
});

test("a card says neither how long ago it changed nor how many pictures it has", () => {
  const images = ["first.png"];
  const items = [{ kind: "user", images: ["a.png", "b.png"] }];
  for (const updatedAt of [Date.now(), Date.now() - 480000]) {
    drawn({ state: "running", images, items, updatedAt }, (tile) => assert.equal(tile.querySelector(".card-meta").children.length, 0));
    drawn({ column: "planning", images, items, updatedAt }, (tile) => {
      assert.equal(tile.querySelector(".card-meta").textContent, "Paused");
      assert.equal(tile.querySelector(".card-meta").children.length, 1);
      assert.equal(tile.querySelector(".card-open").getAttribute("aria-label"), "Fix the form, Paused");
    });
  }
});

test("a card idle for longer than usual says for how long beside its state", () => {
  const hour = 3600000;
  const now = Date.now();
  const passes = [10, 20, 30, 40, 50].map((minutes) => card({ id: `p${minutes}`, column: "done", stays: [{ column: "planning", at: now - 24 * hour - minutes * 60000, left: now - 24 * hour }] }));
  const look = (tile) => {
    assert.equal(tile.querySelector(".lead").textContent, "Paused");
    assert.ok(tile.querySelector(".sep"));
    assert.equal(tile.querySelector(".time").textContent, "3h");
    assert.equal(tile.querySelector(".card-open").getAttribute("aria-label"), "Fix the form, Paused, Idle for 3h");
  };
  drawn({ column: "planning", stays: [{ column: "planning", at: now - 3 * hour }] }, look, passes);
});

test("a state that says more than working keeps its words", () => {
  drawn({ column: "planning" }, (tile) => assert.equal(tile.querySelector(".lead").textContent, "Paused"));
  drawn({ column: "review", opinion: { state: "running" } }, (tile) => assert.equal(tile.querySelector(".lead").textContent, "Reading the changes…"));
});

function chosen(name, fresh = true) {
  if (fresh) state.cards = [card({ taskType: "task", taskTypeBy: "agent" })];
  const seen = [];
  const update = () => seen.push([state.cards[0].taskType, state.cards[0].taskTypeBy]);
  const [type] = cardProps(state.cards[0], update);
  body.append(type);
  type.click();
  const rows = body.querySelectorAll(".sel-row");
  assert.deepEqual(rows.map((row) => row.querySelector(".sel-label").textContent), ["Bug", "Feature", "Task"]);
  rows.find((row) => row.textContent.includes(name)).click();
  type.remove();
  return seen;
}

test("a type chosen in the menu shows at once and goes to the server", async () => {
  const seen = chosen("Bug");
  assert.deepEqual(seen, [["bug", "hand"]]);
  await settle();
  assert.deepEqual(sent, [["PATCH", "/api/cards/c", '{"taskType":"bug"}']]);
  assert.deepEqual(seen, [["bug", "hand"]]);
});

test("a type the server refuses goes back to what it was", async () => {
  accepts = false;
  const seen = chosen("Feature");
  await settle();
  await settle();
  assert.deepEqual(seen, [
    ["feature", "hand"],
    ["task", "agent"],
  ]);
});

function held() {
  const waiting = [];
  globalThis.fetch = () => new Promise((done) => waiting.push((ok) => done({ ok, status: ok ? 200 : 500, headers: { get: () => null }, json: async () => ({}) })));
  return async (which, ok) => {
    waiting[which](ok);
    await settle();
    await settle();
  };
}

const heard = (told) => (state.cards = heardTask(state.cards, told));
const kept = () => [state.cards[0].taskType, state.cards[0].taskTypeBy];

test("a refused type never covers what the server told while it was on its way", async () => {
  const answer = held();
  chosen("Bug");
  heard(card({ taskType: "feature", taskTypeBy: "issue" }));
  await answer(0, false);
  assert.deepEqual(kept(), ["feature", "issue"]);
});

test("a type the server told between two refused ones is the one that comes back", async () => {
  const answer = held();
  chosen("Bug");
  heard(card({ taskType: "feature", taskTypeBy: "issue" }));
  chosen("Task", false);
  await answer(0, false);
  await answer(1, false);
  assert.deepEqual(kept(), ["feature", "issue"]);
});

test("a late yes to an older type never covers what the server told after it was sent", async () => {
  for (const [answered, wanted] of [
    [[[0, true], [1, false]], ["feature", "issue"]],
    [[[1, false], [0, true]], ["feature", "issue"]],
    [[[0, true], [1, true]], ["task", "hand"]],
    [[[1, true], [0, true]], ["task", "hand"]],
  ]) {
    const answer = held();
    chosen("Bug");
    heard(card({ taskType: "feature", taskTypeBy: "issue" }));
    chosen("Task", false);
    for (const [which, ok] of answered) await answer(which, ok);
    assert.deepEqual(kept(), wanted, JSON.stringify(answered));
  }
});

test("a refused type still goes back when the server told only something else of the task", async () => {
  const answer = held();
  chosen("Bug");
  heard({ task: "c", patch: { set: { title: "Renamed" }, count: 0 } });
  assert.deepEqual(kept(), ["bug", "hand"]);
  await answer(0, false);
  assert.deepEqual(kept(), ["task", "agent"]);
  assert.equal(state.cards[0].title, "Renamed");
});

test("of two types chosen in a row, the last one the server took stays, whatever order it answers in", async () => {
  for (const [answered, wanted] of [
    [[[1, true], [0, false]], ["feature", "hand"]],
    [[[0, false], [1, true]], ["feature", "hand"]],
    [[[1, true], [0, true]], ["feature", "hand"]],
    [[[0, true], [1, false]], ["bug", "hand"]],
    [[[1, false], [0, true]], ["bug", "hand"]],
    [[[0, false], [1, false]], ["task", "agent"]],
    [[[1, false], [0, false]], ["task", "agent"]],
  ]) {
    const answer = held();
    chosen("Bug");
    chosen("Feature", false);
    for (const [which, ok] of answered) await answer(which, ok);
    assert.deepEqual(kept(), wanted, JSON.stringify(answered));
  }
});
