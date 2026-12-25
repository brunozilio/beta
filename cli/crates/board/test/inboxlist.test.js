import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";
import { Watcher, element, fakeDom, press } from "./fakedom.js";

const body = fakeDom();
const app = element("div");
body.append(app);
const heard = new Set();
const pressed = new Set();
const asked = [];
const posted = [];
const marks = { id: "ana", read: {}, snoozed: {} };
const DRAWING = { screen: "{{List}}{{Filter}}", decisions: ["List", "Filter"].map((name) => ({ name, options: [{ name: "One", html: "<b>" }, { name: "Two", html: "<i>" }] })) };
let frames = [];

Object.assign(Object.getPrototypeOf(element()), { value: "", setSelectionRange() {}, blur() {}, insertBefore(child) { this.append(child); }, animate: () => ({ finished: Promise.resolve() }) });
Object.assign(globalThis.document, {
  documentElement: element("html"),
  addEventListener: (kind, run) => ({ keydown: heard, pointerdown: pressed })[kind]?.add(run),
  removeEventListener: (kind, run) => ({ keydown: heard, pointerdown: pressed })[kind]?.delete(run),
  getElementById: () => app,
  querySelector: () => null,
  querySelectorAll: () => [],
});
globalThis.window.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.getComputedStyle = () => ({ getPropertyValue: () => "" });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
globalThis.history = { pushState() {}, replaceState() {} };
globalThis.CSS = { escape: (text) => text };
globalThis.requestAnimationFrame = (run) => frames.push(run);
globalThis.setInterval = () => 1;
globalThis.setTimeout = (run, wait) => (wait === 0 ? frames.push(run) : 1);
globalThis.ResizeObserver = class {
  observe() {}
};
globalThis.EventSource = class {
  addEventListener() {}
  close() {}
};
globalThis.fetch = async (address, options = {}) => {
  const path = address.split("?")[0];
  if (path.startsWith("/api/cards/") && options.method === "POST") {
    posted.push(path);
    return { ok: true, status: 200, json: async () => ({ id: path.split("/")[3] }) };
  }
  if (path.endsWith("/drawing")) return { ok: true, status: 200, json: async () => DRAWING };
  if (!path.startsWith("/api/inbox")) return { ok: false, status: 503, json: async () => ({}) };
  const sent = JSON.parse(options.body || "null");
  if (sent) asked.push([path, sent]);
  if (sent && "until" in sent) sent.until ? (marks.snoozed[sent.key] = sent.until) : delete marks.snoozed[sent.key];
  for (const key of sent?.keys || []) marks.read[key] = 1;
  return { ok: true, status: 200, json: async () => structuredClone(marks) };
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { open, render, state } = await import("../page/app.js");
const { openCommand } = await import("../page/command.js");
const { openBox } = await import("../page/lightbox.js");
const { fetchMarks } = await import("../page/marks.js");

const settled = async () => {
  for (let turn = 0; turn < 4; turn += 1) {
    await new Promise((done) => setImmediate(done));
    for (const run of frames.splice(0)) run();
  }
};
const TOMORROW = new Date(new Date().getFullYear(), new Date().getMonth(), new Date().getDate() + 1, 9).getTime();
const task = (id, at, more = {}) => ({ id, key: id.toUpperCase(), title: `Task ${id}`, column: "working", state: "failed", items: [{ id: "e", kind: "error", text: "boom", at }], queued: [], pull: null, planState: "none", owner: { id: "ana" }, assignee: null, model: "a:one", updatedAt: at, ...more });
const keyOf = (id) => `${id}:failed:e`;

const rows = () => app.querySelectorAll(".in-row").filter((each) => !each.className.includes("in-ghost"));
const titles = () => rows().map((each) => each.querySelector(".in-title").textContent);
const on = () => rows().find((each) => each.className.includes("on"))?.querySelector(".in-title").textContent;
const one = (name) => app.querySelector(name);
const field = () => one(".in-column")?.querySelector(".dock-text");

function type(text) {
  field().focus();
  field().value = text;
  field().dispatchEvent(new Event("input"));
}

function pointerDown(target) {
  for (const run of [...pressed]) run({ target, button: 0 });
}

function leaveField() {
  globalThis.document.activeElement = body;
  one(".in-column").dispatchEvent(new Event("focusout"));
}

async function repaint() {
  render();
  await settled();
}

async function settle(id) {
  const at = state.cards.findIndex((each) => each.id === id);
  state.cards[at] = { ...state.cards[at], state: "running" };
  await repaint();
}

async function inbox(cards, snoozed = {}) {
  Object.assign(marks, { read: {}, snoozed });
  Object.assign(state, { may: { drive: true, approve: true }, cards, models: ["a:one"] });
  await fetchMarks();
  open({ name: "board" });
  open({ name: "inbox" });
  await settled();
  asked.length = posted.length = 0;
}

beforeEach(() => (globalThis.document.activeElement = body));

test("with nothing waiting there is only All clear: nothing settled, no detail and no message field", async () => {
  await inbox([task("a", 1, { state: "idle", column: "done" })]);
  assert.match(one(".in-clear").textContent, /All clear.*New task/);
  assert.equal(one(".in-all").children.length, 1);
  assert.equal(one(".in-detail").textContent, "");
  assert.equal(one(".dock-wrap"), null);
});

test("with an item selected the message field is at the foot of its detail and writes to its task", async () => {
  await inbox([task("a", 1), task("b", 2)]);
  assert.deepEqual([titles(), on()], [["Task b", "Task a"], "Task b"]);
  assert.equal(one(".dock-wrap").parentNode, one(".in-column"));
  assert.equal(state.view.task, "b");
  await settle("b");
  await settle("a");
  assert.equal(one(".dock-wrap"), null);
  assert.equal(state.view.task, "");
});

test("a draft is kept while the field is hidden", async () => {
  await inbox([task("a", 1)]);
  type("half a thought");
  globalThis.document.activeElement = body;
  await settle("a");
  assert.equal(one(".dock-wrap"), null);
  state.cards = [task("a", 1)];
  await repaint();
  assert.equal(field().value, "half a thought");
  type("");
});

test("New task, c and n open the Board with the focus in its field when nothing is selected", async () => {
  const ways = [() => one(".in-clear").querySelector(".btn").click(), () => press(window, "c"), () => press(window, "n")];
  for (const way of ways) {
    await inbox([]);
    globalThis.document.activeElement = body;
    way();
    assert.equal(state.view.name, "board");
    assert.equal(globalThis.document.activeElement, one(".dock-text"));
  }
  await inbox([task("a", 1)]);
  press(window, "c");
  assert.equal(state.view.name, "inbox");
  assert.equal(globalThis.document.activeElement, field());
});

test("a box open over the page closes when another screen takes its place", async () => {
  await inbox([task("a", 1)]);
  openBox({ label: "Pictures" }).show();
  await repaint();
  assert.ok(body.querySelector(".rv-box"));
  open({ name: "board" });
  assert.equal(body.querySelector(".rv-box"), null);
});

test("what is typed in the command search, or over any other box, never reaches the box under it", async () => {
  await inbox([task("a", 1)]);
  const heard = [];
  const box = openBox({ label: "Pictures", move: () => heard.push("move"), lettered: (key) => heard.push(key) });
  box.show();
  const keyed = (target, key) => {
    const event = Object.assign(new Event("keydown", { cancelable: true }), { key, stopPropagation: () => heard.push(`stopped ${key}`) });
    Object.defineProperty(event, "target", { value: target });
    window.dispatchEvent(event);
    return event.defaultPrevented;
  };
  openCommand();
  const input = body.querySelector(".command-input");
  const above = element("div");
  const button = element("button");
  above.setAttribute("aria-modal", "true");
  above.append(button);
  body.append(above);
  for (const target of [input, button]) for (const key of ["a", "j", "Enter", "ArrowLeft", "Tab", "Escape"]) assert.equal(keyed(target, key), false, key);
  assert.deepEqual(heard, []);
  assert.ok(body.querySelector(".rv-box"));
  openCommand();
  above.remove();
  assert.equal(body.querySelector(".command-input"), null);
  assert.equal(keyed(body.querySelector(".rv-box-close"), "a"), true);
  assert.equal(keyed(body, "b"), true);
  assert.deepEqual(heard, ["a", "stopped a", "b", "stopped b"]);
  box.shut();
});

const input = { width: 1280, height: 800, decisions: DRAWING.decisions.map(({ name, options }) => ({ name, options: options.map((each) => each.name) })) };
const drawn = (id, at, picks) => task(id, at, { column: "planning", state: "running", items: [{ id: "d", kind: "tool", name: "DrawScreen", status: "running", input: { ...input, drawing: `${id}.json`, picks } }, { id: "q", kind: "ask", ask: "question", status: "pending", drawing: "d", questions: [{ text: "List" }], at: id === "b" ? 2 : 1 }] });
const boxed = () => body.querySelector(".rv-box");
const pictures = (root) => root.querySelectorAll(".preview").map(({ children: [frame] }) => frame.getAttribute("srcdoc").split("<body>")[1]);

async function told(card) {
  state.cards = [drawn("a", 1, [null, null]), card];
  await repaint();
  Watcher.changed();
}

async function drawings(picks) {
  state.me = { ...state.me, id: "ana" };
  await inbox([drawn("a", 1, [null, null]), drawn("b", 2, picks)]);
  await settled();
  assert.equal(on(), "Task b");
}

test("a drawing with the focus on one of its pictures is drawn again when an earlier pick changes, and only then", async () => {
  await drawings([0, null]);
  const second = () => one(".in-detail").querySelectorAll(".draw-see")[1];
  const before = second();
  before.focus();
  await told(drawn("b", 3, [0, null]));
  assert.equal(second(), before);
  await told(drawn("b", 4, [1, null]));
  assert.notEqual(second(), before);
  assert.deepEqual(pictures(one(".in-detail")), ["<i><b>", "<i><i>"]);
  assert.equal(globalThis.document.activeElement, second());
  second().click();
  assert.deepEqual(pictures(boxed()), ["<i><b>", "<i><i>"]);
  press(window, "Escape");
});

test("closing the open pictures gives the focus back to the one clicked, even when its screen was drawn again under them", async () => {
  await drawings([null, null]);
  const second = () => one(".in-detail").querySelectorAll(".draw-see")[1];
  const before = second();
  before.focus();
  before.click();
  await told(drawn("b", 3, [null, null]));
  assert.ok(boxed());
  assert.equal(before.isConnected, false);
  press(window, "Escape");
  assert.equal(boxed(), null);
  assert.equal(globalThis.document.activeElement, second());
});

test("the drawn options open over the page stay while their decision is asked, and close when it is answered elsewhere or the next task comes", async () => {
  await drawings([null, null]);
  one(".draw-see").click();
  assert.ok(boxed().querySelectorAll(".draw-pick").every((each) => !each.hasAttribute("disabled")));
  await told(drawn("b", 3, [null, null]));
  assert.ok(boxed());
  await told(drawn("b", 4, [0, null]));
  assert.equal(boxed(), null);
  one(".draw-see").click();
  assert.ok(boxed());
  await told(drawn("b", 4.5, [1, null]));
  assert.equal(boxed(), null);
  one(".draw-see").click();
  assert.ok(boxed());
  await told(task("b", 5, { state: "running", items: [] }));
  assert.equal(on(), "Task a");
  assert.equal(boxed(), null);
  press(window, "b");
  await settled();
  assert.deepEqual(posted, []);
});

test("the snoozed line opens and closes, keeps the focus over a repaint and is gone with none", async () => {
  await inbox([task("a", 1), task("b", 2)], { [keyOf("a")]: TOMORROW, [keyOf("b")]: TOMORROW + 1 });
  assert.equal(one(".in-naps").textContent, "2 snoozed");
  assert.equal(one(".in-nap"), null);
  one(".in-naps").focus();
  one(".in-naps").click();
  assert.equal(one(".in-naps").getAttribute("aria-expanded"), "true");
  assert.equal(globalThis.document.activeElement, one(".in-naps"));
  assert.match(one(".in-nap").textContent, /^Task aSnoozed until tomorrow, 0?9:00.*Bring back$/);
  await repaint();
  assert.equal(app.querySelectorAll(".in-nap").length, 2);
  assert.equal(globalThis.document.activeElement, one(".in-naps"));
  one(".in-naps").click();
  assert.equal(one(".in-nap"), null);
  await inbox([task("a", 1)]);
  assert.equal(one(".in-naps"), null);
});

test("Bring back asks the server, puts the item in the list, selects it and gives it the focus", async () => {
  await inbox([task("a", 1), task("b", 2)], { [keyOf("a")]: TOMORROW });
  assert.deepEqual([titles(), one(".in-naps").textContent], [["Task b"], "1 snoozed"]);
  one(".in-naps").click();
  one(".in-wake").focus();
  one(".in-wake").click();
  await settled();
  assert.deepEqual(asked[0], ["/api/inbox/snooze", { key: keyOf("a"), until: null }]);
  assert.deepEqual([titles(), on(), one(".in-naps")], [["Task b", "Task a"], "Task a", null]);
  assert.equal(globalThis.document.activeElement.getAttribute("data-key"), keyOf("a"));
});

test("an item settled elsewhere leaves the list and the next one is selected, or the one before the last", async () => {
  await inbox([task("a", 1), task("b", 2), task("c", 3)]);
  rows()[1].click();
  await settled();
  assert.equal(on(), "Task b");
  await settle("b");
  assert.deepEqual([titles(), on()], [["Task c", "Task a"], "Task a"]);
  await settle("a");
  assert.deepEqual([titles(), on()], [["Task c"], "Task c"]);
  assert.match(one(".in-detail").textContent, /Task c/);
});

test("a key meant for the item that just left decides nothing on the next one", async (given) => {
  given.mock.timers.enable({ apis: ["Date"], now: Date.now() });
  await inbox([task("a", 1), task("b", 2)]);
  await settle("b");
  const key = (name) => {
    const event = Object.assign(new Event("keydown", { cancelable: true }), { key: name });
    for (const run of [...heard]) run(event);
  };
  const before = asked.length;
  key("r");
  assert.deepEqual([asked.length - before, posted.length], [0, 0]);
  given.mock.timers.tick(1000);
  key("r");
  assert.deepEqual(posted, ["/api/cards/a/message"]);
});

test("while a message is written the item leaves the list, but the field and its task stay until the focus leaves", async () => {
  await inbox([task("a", 1), task("b", 2)]);
  type("wait, use the other");
  await settle("b");
  assert.deepEqual([titles(), on()], [["Task a"], undefined]);
  assert.deepEqual([state.view.task, field().value, one(".in-detail").inert], ["b", "wait, use the other", true]);
  type("");
  await settled();
  assert.equal(state.view.task, "b");
  globalThis.document.activeElement = body;
  one(".in-column").dispatchEvent(new Event("focusout"));
  await settled();
  assert.deepEqual([state.view.task, on(), field().value, one(".in-detail").inert], ["a", "Task a", "", false]);
});

test("a press on the list that leaves a message keeps its row until the click, however long it is held", async () => {
  await inbox([task("a", 1), task("b", 2), task("c", 3)]);
  rows()[1].click();
  await settled();
  type("wait, use the other");
  await settle("b");
  const target = rows()[0];
  pointerDown(target);
  leaveField();
  await settled();
  await repaint();
  assert.equal(rows()[0], target);
  assert.equal(state.view.task, "b");
  window.dispatchEvent(new Event("pointerup"));
  target.click();
  await settled();
  assert.deepEqual([state.view.task, on(), one(".in-detail").inert], ["c", "Task c", false]);
});

test("a press that lands on nothing still lets the settled item go when it ends", async () => {
  await inbox([task("a", 1), task("b", 2)]);
  type("wait, use the other");
  await settle("b");
  pointerDown(one(".in-list"));
  leaveField();
  await settled();
  assert.equal(state.view.task, "b");
  window.dispatchEvent(new Event("pointerup"));
  await settled();
  assert.deepEqual([state.view.task, on()], ["a", "Task a"]);
});

test("New task opens the Board when the last item was settled while its message was written, and the draft stays with its task", async () => {
  await inbox([task("a", 1)]);
  type("wait, use the other");
  await settle("a");
  assert.equal(state.view.task, "a");
  const button = one(".in-clear").querySelector(".btn");
  pointerDown(button);
  leaveField();
  await settled();
  window.dispatchEvent(new Event("pointerup"));
  button.click();
  await settled();
  assert.equal(state.view.name, "board");
  assert.equal(globalThis.document.activeElement, one(".dock-text"));
  assert.equal(one(".dock-text").value, "");
  await inbox([task("a", 1)]);
  assert.equal(field().value, "wait, use the other");
  type("");
});

test("a press that starts in the field and ends outside its column protects the message no longer than the focus", async () => {
  for (const end of ["pointerup", "pointercancel", "blur"]) {
    await inbox([task("a", 1), task("b", 2)]);
    type("wait, use the other");
    await settle("b");
    pointerDown(field());
    window.dispatchEvent(new Event(end));
    await settled();
    assert.equal(state.view.task, "b", end);
    leaveField();
    await settled();
    assert.deepEqual([state.view.task, on()], ["a", "Task a"], end);
  }
});

test("a message written to an item that was settled goes to its task, and then the next one is selected", async () => {
  await inbox([task("a", 1), task("b", 2)]);
  type("wait, use the other");
  await settle("b");
  posted.length = 0;
  one(".dock-wrap").querySelector(".send").click();
  one(".in-column").dispatchEvent(new Event("click"));
  await settled();
  assert.deepEqual(posted, ["/api/cards/b/message"]);
  assert.deepEqual([state.view.task, on()], ["a", "Task a"]);
});
