import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const late = [];
const shape = Object.getPrototypeOf(element());
Object.assign(shape, { value: "", setSelectionRange() {}, insertBefore(child) { this.append(child); }, animate() {} });
Object.assign(globalThis.document, { documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
globalThis.window.matchMedia = () => ({ matches: true, addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
globalThis.requestAnimationFrame = () => 1;
globalThis.setInterval = () => 1;
globalThis.setTimeout = () => 1;
globalThis.ResizeObserver = class {
  observe() {}
};
globalThis.EventSource = class {
  close() {}
};
globalThis.createImageBitmap = () => new Promise((resolve) => late.push(resolve));
globalThis.FileReader = class {
  readAsDataURL(file) {
    this.result = `data:image/png;base64,${file.name}`;
    this.onload?.();
  }
};
globalThis.fetch = (path, options = {}) => (options.method && options.method !== "GET" ? new Promise((resolve) => late.push(resolve)) : Promise.resolve({ ok: false, status: 503, json: async () => ({}) }));

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { mountDock } = await import("../page/composer.js");
const { startTask } = await import("../page/taskmenu.js");
const settled = () => new Promise((done) => setImmediate(done));
const answer = async (status, given) => {
  late.shift()({ ok: status === 200, status, json: async () => given, text: async () => JSON.stringify(given) });
  await settled();
};

const task = (id) => ({ id, key: id.toUpperCase(), title: id, column: "working", state: "idle", items: [], queued: [], pull: null, model: "a:one" });
const facing = (id) => ({ name: "card", id });

function dock() {
  late.length = 0;
  state.may = { drive: true, approve: true };
  state.cards = [task("a"), task("b")];
  state.view = facing("a");
  const panel = element("main");
  body.append(panel);
  mountDock(panel);
  const field = panel.querySelector(".dock-text");
  const type = (text) => {
    field.value = text;
    field.selectionStart = field.selectionEnd = text.length;
    field.dispatchEvent(new Event("input"));
  };
  const show = (id) => {
    state.view = facing(id);
    mountDock(panel);
  };
  return { panel, field, type, show, send: () => panel.querySelector(".send").click(), images: () => panel.querySelectorAll(".dock-thumb").length };
}

test("a message that could not be sent comes back before what was typed meanwhile", async () => {
  const { field, type, send } = dock();
  type("first");
  send();
  assert.equal(field.value, "");
  type("second");
  await answer(500, { error: "down" });
  assert.equal(field.value, "first\nsecond");
});

test("a message that was sent leaves what was typed meanwhile alone", async () => {
  const { field, type, send } = dock();
  type("first");
  send();
  type("second");
  await answer(200, { id: "a" });
  assert.equal(field.value, "second");
});

test("a message that could not be sent goes back to its own task's draft", async () => {
  const { field, type, send, show } = dock();
  type("for a");
  send();
  show("b");
  await answer(500, { error: "down" });
  assert.equal(field.value, "");
  show("a");
  assert.equal(field.value, "for a");
});

test("a queued message offers only to send it now and to remove it, with no key drawn beside it", () => {
  const { panel, show } = dock();
  state.cards[0].queued = [{ id: "q", text: "queued" }, { id: "r", text: "later" }];
  show("a");
  const rows = panel.querySelectorAll(".queued-in");
  const named = (row) => row.querySelectorAll(".icon-btn").map((each) => each.getAttribute("aria-label"));
  assert.deepEqual(rows.map(named), [["Send now: queued", "Remove queued message: queued"], ["Send now: later", "Remove queued message: later"]]);
  assert.ok(rows.every((row) => !row.querySelector("kbd")));
  assert.deepEqual(rows.map((row) => row.querySelector(".icon-btn").dataset.keys), ["⌘ ↵", ""]);
});

test("a queued message taken back to edit with arrow up goes to its own task's draft", async () => {
  const { field, show } = dock();
  state.cards[0].queued = [{ id: "q", text: "queued" }];
  show("a");
  field.dispatchEvent(Object.assign(new Event("keydown", { cancelable: true }), { key: "ArrowUp" }));
  show("b");
  await answer(200, { removed: { id: "q", text: "queued", images: [] } });
  assert.equal(field.value, "");
  show("a");
  assert.equal(field.value, "queued");
});

test("an image read late is attached to the draft it was dropped on", async () => {
  const { field, images, show } = dock();
  const paste = new Event("paste", { cancelable: true });
  paste.clipboardData = { files: [{ name: "shot", type: "image/png", size: 1 }], items: [] };
  field.dispatchEvent(paste);
  show("b");
  late.shift()({ width: 4, height: 4 });
  await settled();
  assert.equal(images(), 0);
  show("a");
  assert.equal(images(), 1);
});

const waiting = (more = {}) => ({ ...task("a"), planState: "pending", items: [{ id: "p", kind: "plan", plan: "# X\n\n1. One\n2. Two", outline: { steps: ["One", "Two"] } }], ...more });

function planned(more, may = { drive: true, approve: true }) {
  const shown = dock();
  state.may = may;
  state.cards = [waiting(more)];
  shown.show("a");
  const asked = [];
  const before = globalThis.fetch;
  globalThis.fetch = (path, options = {}) => (options.method === "POST" && asked.push([path.split("?")[0], JSON.parse(options.body || "null")]), before(path, options));
  const labels = () => (shown.show("a"), shown.panel.querySelectorAll(".plan-acts").flatMap((each) => each.children.map((button) => button.children[0]?.text || button.textContent)));
  const press = (label) => shown.panel.querySelector(".plan-acts").children.find((button) => button.textContent.startsWith(label)).click();
  return { ...shown, asked, labels, press, end: () => (globalThis.fetch = before) };
}

test("the answer to a waiting plan sits on the message field, and what is typed there asks for the change", async () => {
  const { panel, type, send, asked, labels, press, field, show, end } = planned();
  assert.deepEqual(labels(), ["Ask for a change", "Accept plan"]);
  assert.equal(field.placeholder, "What should change?");
  type("Smaller steps");
  send();
  assert.deepEqual(asked.pop(), ["/api/cards/a/plan", { choice: "keep", feedback: "Smaller steps", comments: [] }]);
  await answer(200, { ...waiting(), planState: "none" });
  assert.deepEqual(labels(), []);
  Object.assign(state.cards[0], waiting());
  show("a");
  press("Accept plan");
  assert.deepEqual(asked.pop(), ["/api/cards/a/plan", { choice: "accept" }]);
  await answer(200, { ...waiting(), planState: "accepted" });
  assert.deepEqual(labels(), []);
  assert.equal(panel.querySelector(".plan-bar"), null);
  end();
});

test("a task that was refused its folder says so in place of the acceptance until a new check passes", async () => {
  const { panel, asked, labels, press, end } = planned({ stuck: { write: "blocked by the guardrail: /x", run: "no sandbox" } });
  assert.deepEqual(labels(), ["Try again", "Accept anyway"]);
  assert.match(panel.querySelector(".plan-bar").textContent, /Writing files and running commands were refused/);
  const raw = panel.querySelector(".stuck-raw");
  assert.equal(raw.hidden, true);
  panel.querySelector(".stuck-more").click();
  assert.equal(raw.hidden, false);
  assert.match(raw.textContent, /blocked by the guardrail: \/x.*no sandbox/);
  press("Try again");
  assert.equal(asked.pop()[0], "/api/cards/a/probe");
  assert.equal(labels()[0], "Checking…");
  await answer(200, { ...waiting(), stuck: null });
  assert.deepEqual(labels(), ["Ask for a change", "Accept plan"]);
  end();
});

test("whoever only approves may accept and nothing else, and whoever watches gets no bar", () => {
  const { labels, end } = planned({}, { drive: false, approve: true });
  assert.deepEqual(labels(), ["Accept plan"]);
  end();
  const watching = planned({}, { drive: false, approve: false });
  assert.deepEqual(watching.labels(), []);
  watching.end();
});

test("a plan asked for again after the delivery leads back to it, and the pull request leaves the main button to that", async () => {
  const items = [{ id: "v", kind: "verdict", approved: true }, ...waiting().items];
  const pull = { number: 7, state: "OPEN", mergeable: "CONFLICTING" };
  const { panel, asked, labels, press, end } = planned({ column: "planning", items, pull });
  assert.deepEqual(labels(), ["Ask for a change", "Accept plan", "Back to delivery"]);
  assert.equal(panel.querySelector(".plan-acts").children.find((each) => each.className.includes("primary")).textContent, "Back to delivery");
  press("Back to delivery");
  assert.deepEqual(asked.pop(), ["/api/cards/a/plan", { choice: "return" }]);
  await answer(200, { ...waiting({ items, pull }), column: "review", planState: "accepted", state: "idle" });
  assert.deepEqual(labels(), []);
  end();
});

test("retrying a built task writes to it even with no session, and only one being planned starts its plan", async () => {
  const { retry } = await import("../page/inboxitem.js");
  const { asked, end } = planned({});
  retry({ card: { id: "a", column: "review", session: "" } });
  retry({ card: { id: "a", column: "planning", session: "" } });
  assert.deepEqual(asked.map(([path]) => path), ["/api/cards/a/message", "/api/cards/a/start"]);
  await answer(200, {});
  await answer(200, {});
  end();
});

const lists = () => body.querySelectorAll(".sel-row").map((row) => row.querySelector(".sel-label").textContent);

test("a new task with no model chosen asks for one and keeps what was typed", () => {
  const { panel, field, type, send } = dock();

  Object.assign(state, { view: { name: "board" }, cards: [], models: ["a:one", "b:two"], picked: {} });
  mountDock(panel);
  type("Save the cart");
  send();
  assert.equal(field.value, "Save the cart");
  assert.equal(late.length, 0);
  assert.deepEqual(lists(), ["one", "two"]);
  body.querySelectorAll(".sel-row")[1].click();
  assert.equal(state.picked.model, "b:two");
  send();
  assert.equal(field.value, "");
  assert.equal(late.length, 1);
});

test("a task that came with no model asks for one and then begins", async () => {
  const { panel, type } = dock();

  Object.assign(state, { view: { name: "board" }, models: ["a:one", "b:two"], cards: [{ ...task("a"), column: "backlog", model: "" }] });
  mountDock(panel);
  await startTask("a");
  assert.equal(late.length, 0);
  body.querySelectorAll(".sel-row")[1].click();
  assert.equal(state.cards[0].model, "b:two");
  await answer(200, state.cards[0]);
  await settled();
  assert.equal(late.length, 1);
  assert.equal(body.querySelectorAll(".sel").length, 0);
});
