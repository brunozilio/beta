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
  addEventListener() {}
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
const { dockTyped, mountDock } = await import("../page/composer.js");
const { inQueue, inTalk } = await import("../page/sending.js");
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

const talk = (id) => inTalk(state.cards.find((each) => each.id === id));

test("a message shows at once and, not sent, stays in the conversation to be tried again or edited", async () => {
  const { field, type, send } = dock();
  type("first");
  send();
  assert.equal(field.value, "");
  assert.deepEqual(talk("a").map(({ text, failed, slow }) => [text, failed, slow]), [["first", false, false]]);
  type("second");
  await answer(500, { error: "down" });
  assert.equal(field.value, "second");
  assert.equal(talk("a")[0].failed, true);
  talk("a")[0].again();
  assert.equal(talk("a")[0].failed, false);
  await answer(500, { error: "down" });
  talk("a")[0].edit();
  assert.equal(field.value, "first\nsecond");
  assert.deepEqual(talk("a"), []);
});

test("trying again sends the same name, so the server hears the message once", async () => {
  const { type, send } = dock();
  const sent = [];
  const before = globalThis.fetch;
  globalThis.fetch = (path, options = {}) => (options.method === "POST" && sent.push(JSON.parse(options.body)), before(path, options));
  type("once");
  send();
  await answer(500, { error: "down" });
  talk("a")[0].again();
  await answer(200, { id: "a" });
  assert.equal(sent.length, 2);
  assert.match(sent[0].id, /^[0-9a-f]{32}$/);
  assert.equal(sent[0].id, sent[1].id);
  globalThis.fetch = before;
});

test("a message that was sent leaves what was typed meanwhile alone and gives its place to the task's own", async () => {
  const { field, type, send } = dock();
  type("first");
  send();
  type("second");
  const [{ id }] = talk("a");
  const said = { id, kind: "user", text: "first" };
  await answer(200, { id: "a", items: [said], updatedAt: 5 });
  assert.equal(field.value, "second");
  assert.deepEqual([talk("a"), state.cards[0].items], [[], [said]]);
});

test("the task's own message heard before the answer is never shown twice, and an older answer changes nothing", async () => {
  const { type, send } = dock();
  type("first");
  send();
  const said = { id: talk("a")[0].id, kind: "user", text: "first" };
  Object.assign(state.cards[0], { items: [said, { id: "x", kind: "text", text: "On it" }], updatedAt: 9 });
  assert.deepEqual(talk("a"), []);
  await answer(200, { id: "a", items: [said], updatedAt: 5 });
  assert.equal(state.cards[0].items.length, 2);
});

test("two messages of one task go one after the other", async () => {
  const { type, send } = dock();
  type("one");
  send();
  type("two");
  send();
  assert.equal(late.length, 1);
  await answer(200, { id: "a" });
  assert.equal(late.length, 1);
  await answer(200, { id: "a" });
  assert.deepEqual(talk("a"), []);
});

test("a message sent while the agent works shows at once in the queue, with nothing to press until it is there", async () => {
  const { panel, type, send, show } = dock();
  state.cards[0].state = "running";
  type("later");
  send();
  show("a");
  assert.deepEqual(talk("a"), []);
  const row = panel.querySelector(".queued");
  assert.equal(row.querySelector(".queued-text").textContent, "later");
  assert.ok(row.querySelectorAll(".icon-btn").every((each) => each.hidden));
  const [{ id }] = inQueue(state.cards[0]);
  await answer(200, { ...state.cards[0], queued: [{ id, text: "later" }] });
  show("a");
  assert.equal(panel.querySelectorAll(".queued").length, 1);
  assert.ok(row.querySelectorAll(".icon-btn").every((each) => !each.hidden));
});

test("a message that could not be sent stays in its own task's conversation", async () => {
  const { field, type, send, show } = dock();
  type("for a");
  send();
  show("b");
  await answer(500, { error: "down" });
  assert.equal(field.value, "");
  assert.deepEqual([talk("a").length, talk("b").length], [1, 0]);
  assert.deepEqual(dockTyped().texts, [["a", "for a"]]);
  show("a");
  talk("a")[0].edit();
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

test("where no conversation shows, a message that could not be sent comes back to the field", async () => {
  const { panel, field, type, send } = dock();
  state.view = { ...facing("a"), look: "review" };
  mountDock(panel);
  type("first");
  send();
  type("second");
  await answer(500, { error: "down" });
  assert.equal(field.value, "first\nsecond");
  assert.deepEqual(talk("a"), []);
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
  assert.deepEqual(lists(), ["one", "two", "More options"]);
  body.querySelectorAll(".sel-row")[1].click();
  assert.equal(state.picked.model, "b:two");
  send();
  assert.equal(field.value, "");
  assert.equal(late.length, 1);
});

test("the message field never asks where a task runs, and a new one leaves the place to the server", () => {
  const { panel, type, send, show } = dock();
  const sent = [];
  const before = globalThis.fetch;
  globalThis.fetch = (path, options = {}) => (options.method === "POST" && sent.push([path.split("?")[0], JSON.parse(options.body)]), before(path, options));
  const controls = () => panel.querySelector(".dock-run").children.map((each) => each.className);
  state.lanes = { workers: [{ id: "server", name: "", limit: 4, busy: 1, online: true }, { id: "a", name: "Mac", limit: 2, busy: 0, online: true }] };
  show("a");
  assert.deepEqual(controls(), ["drop pick", "send"]);
  Object.assign(state, { view: { name: "board" }, cards: [], models: ["a:one"], picked: { model: "a:one" } });
  mountDock(panel);
  assert.deepEqual(controls(), ["drop pick", "send"]);
  type("Save the cart");
  send();
  assert.deepEqual([sent.length, sent[0][0], sent[0][1].description], [1, "/api/cards", "Save the cart"]);
  assert.ok(!("worker" in sent[0][1]));
  globalThis.fetch = before;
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
