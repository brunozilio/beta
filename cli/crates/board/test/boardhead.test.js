import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
Object.assign(globalThis.document, { documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
globalThis.window.matchMedia = () => ({ matches: true, addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
globalThis.requestAnimationFrame = () => 1;
globalThis.setInterval = () => 1;
globalThis.setTimeout = () => 1;
globalThis.EventSource = class {
  addEventListener() {}
  close() {}
};
globalThis.fetch = async () => ({ ok: false, status: 503, json: async () => ({}) });

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { mountBoard } = await import("../page/board.js");

const MINUTE = 60 * 1000;

test("a column's head and its name say the stage alone, with no figure", () => {
  const now = Date.now();
  const passed = { column: "working", at: now - 40 * MINUTE, left: now - 10 * MINUTE };
  const card = (id, more) => ({ id, title: id, column: "working", state: "idle", items: [], stays: [passed], ...more });
  state.cards = [...["a", "b", "c", "d", "e"].map((id) => card(id)), card("asks", { state: "waiting" }), card("shipped", { column: "done" })];
  state.lanes = { working: { limit: 4, busy: 4 } };

  const board = mountBoard(body);
  board.update();

  const names = ["Brief", "Plan", "Build", "Review", "Shipped"];
  assert.deepEqual(body.querySelectorAll(".column-head").map((head) => head.textContent), names);
  assert.deepEqual(body.querySelectorAll(".column").map((column) => column.getAttribute("aria-label")), names);
  assert.equal(body.querySelector(".column-fold").getAttribute("aria-label"), "Shipped");
  board.destroy();
});
