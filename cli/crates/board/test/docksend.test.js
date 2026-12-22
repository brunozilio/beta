import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const late = [];
const shape = Object.getPrototypeOf(element());
Object.assign(shape, { setSelectionRange() {}, insertBefore(child) { this.append(child); }, animate() {} });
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
const settled = () => new Promise((done) => setImmediate(done));
const answer = async (status, given) => {
  late.shift()({ ok: status === 200, status, json: async () => given, text: async () => JSON.stringify(given) });
  await settled();
};

const task = (id) => ({ id, key: id.toUpperCase(), title: id, column: "working", state: "idle", items: [], queued: [], pull: null });
const facing = (id) => ({ name: "card", panes: [{ look: "activity", id }], at: 0 });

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

test("a queued message taken back to edit goes to its own task's draft", async () => {
  const { panel, field, show } = dock();
  state.cards[0].queued = [{ id: "q", text: "queued" }];
  show("a");
  panel.querySelectorAll(".icon-btn").find((each) => each.getAttribute("aria-label")?.startsWith("Edit queued")).click();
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
