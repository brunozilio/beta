import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const app = element("div");
body.append(app);
let address = "";
const heard = {};
Object.assign(Object.getPrototypeOf(app), { value: "", setSelectionRange() {}, insertBefore(child) { this.append(child); }, animate() {} });

Object.assign(globalThis.document, { visibilityState: "visible", documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => app, querySelector: () => null, querySelectorAll: () => [] });
const listen = globalThis.window.addEventListener.bind(globalThis.window);
globalThis.window.addEventListener = (name, run, more) => ((heard[name] ||= []).push(run), listen(name, run, more));
globalThis.window.matchMedia = (query) => ({ matches: query.includes("reduced-motion"), addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
const went = (_state, _title, hash) => (address = location.hash = hash);
globalThis.history = { state: null, pushState: went, replaceState: went };
globalThis.requestAnimationFrame = () => 1;
globalThis.setInterval = () => 1;
globalThis.clearInterval = () => {};
globalThis.setTimeout = () => 1;
globalThis.ResizeObserver = class {
  observe() {}
  disconnect() {}
};
globalThis.EventSource = class {
  addEventListener() {}
  close() {}
};
globalThis.fetch = async () => ({ ok: false, status: 503, json: async () => ({}) });

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { newTask, open, state } = await import("../page/app.js");
const { openCommand } = await import("../page/command.js");
state.ready = true;

const press = (key) => heard.keydown.forEach((run) => run({ key, target: { tagName: "DIV" }, preventDefault() {} }));
const shown = (selector) => Boolean(app.querySelector(selector));

test("the sidebar's Dashboard opens it with no message box, and the box is back on the board", () => {
  open({ name: "board" });
  const item = app.querySelectorAll(".manages").find((each) => each.getAttribute("aria-label") === "Dashboard");
  item.click();
  assert.deepEqual([address, shown(".dash"), shown(".dock-wrap")], ["#/dashboard", true, false]);
  assert.equal(item.getAttribute("aria-current"), "page");
  newTask();
  assert.deepEqual([address, shown(".dash"), shown(".dock-wrap")], ["#/", false, true]);
});

test("g and then d goes to it for who manages, and for nobody else", () => {
  open({ name: "board" });
  press("g");
  press("d");
  assert.equal(address, "#/dashboard");
  open({ name: "board" });
  state.may = { ...state.may, manage: false };
  press("g");
  press("d");
  assert.equal(address, "#/");
  state.may = { ...state.may, manage: true };
});

test("the command menu lists it for who manages alone", () => {
  const listed = (manage) => {
    state.may = { ...state.may, manage };
    openCommand();
    const found = body.textContent.includes("DashboardGD");
    openCommand();
    return found;
  };
  assert.deepEqual([listed(false), listed(true)], [false, true]);
});

test("its address leads to the board for who does not manage", () => {
  state.may = { ...state.may, manage: false };
  open({ name: "dashboard" });
  assert.deepEqual([address, state.view.name, shown(".dash")], ["#/", "board", false]);
  state.may = { ...state.may, manage: true };
});

test("a task that needs attention opens from it", () => {
  globalThis.window.getSelection = () => null;
  state.cards = [{ id: "f", title: "Refund", column: "working", state: "failed", items: [{ kind: "error", id: "e", text: "boom", at: Date.now() }], project: "", createdAt: 1, updatedAt: 2 }];
  open({ name: "dashboard" });
  app.querySelector(".dash-row").click();
  assert.deepEqual([state.view.name, state.view.id], ["card", "f"]);
  assert.match(address, /^#\/task\/f/);
});
