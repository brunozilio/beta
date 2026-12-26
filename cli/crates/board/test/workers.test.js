import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
globalThis.localStorage = { getItem: () => null };
globalThis.location = { origin: "https://b.test" };
const app = `data:text/javascript,${encodeURIComponent("export const state = { lanes: {}, may: { drive: true } }; export const api = async () => ({}); export const attempt = (work) => work();")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { state } = await import(app);
const { placeOf } = await import("../page/workers.js");
const { commandFor, crewPart, nextLimit } = await import("../page/crew.js");
const { mountKeys } = await import("../page/keys.js");
const { brand } = await import("../page/brand.js");
const { waitsOf } = await import("../page/waiting.js");
const { viewOf } = await import("../page/cardview.js");
brand.name = "beta";

const lanes = { workers: [{ id: "server", name: "", limit: 4, busy: 1, online: true }, { id: "a", name: "Mac", limit: 2, busy: 2, online: true }, { id: "b", name: "Old", limit: 2, busy: 0, online: false }] };
const settled = () => new Promise((done) => setImmediate(done));

test("a task names where it runs, and one with no place is on the central server", () => {
  assert.equal(placeOf({ place: { id: "a", name: "Mac" } }, lanes), "Mac");
  assert.equal(placeOf({ place: { id: "gone", name: "Left" } }, lanes), "Left");
  assert.equal(placeOf({}, lanes), "Central server");
});

test("a task whose worker is lost waits in the inbox once per loss and on its card", () => {
  const card = { id: "c", state: "running", column: "working", items: [], place: { id: "a", name: "Mac" }, away: { at: 5 } };
  assert.deepEqual(waitsOf(card).map(({ kind, key }) => [kind, key]), [["worker", "c:worker:5"]]);
  assert.equal(viewOf(card).lead, "Waiting for Mac");
  assert.equal(waitsOf({ ...card, away: null }).length, 0);
});

test("a worker's limit stays from one to eight, and the central server may have none", () => {
  assert.deepEqual([nextLimit({ id: "a", limit: 1 }, -1), nextLimit({ id: "a", limit: 8 }, 1), nextLimit({ id: "server", limit: 8 }, 1)], [1, 8, 0]);
  assert.equal(commandFor("https://b.test"), "beta worker connect https://b.test");
});

test("a worker says only its name, whether it is there and how many tasks it takes", async () => {
  const sent = [];
  const told = { workers: [{ id: "server", limit: 1, online: true, cores: 2 }, { id: "a", name: "Mac", limit: 2, online: false, cores: 8, memory: 1024 ** 3, processor: 34 }] };
  const part = crewPart({ api: async () => told, ask: async (...given) => (sent.push(given), told), toast() {}, saved: { say() {} }, visit() {} });
  body.append(part.element);
  await settled();
  const rows = part.element.querySelectorAll(".set-item").map((each) => each.textContent);
  assert.deepEqual(rows, ["Central serverConnected0 of 1 in use1 task", "MacNo connection0 of 2 in use2 tasks"]);
  const more = part.element.querySelectorAll(".icon-btn").at(-1);
  more.dispatchEvent(new Event("click"));
  await settled();
  assert.deepEqual(sent, [["PUT", "/api/server/workers", { worker: "a", limit: 3 }]]);
  part.destroy();
});

test("a worker shows how much of its limit is in use and follows the board", async () => {
  const told = { workers: [{ id: "server", limit: 0, online: true }, { id: "a", name: "Mac", limit: 4, online: true }, { id: "b", name: "Old", limit: 2, online: true }, { id: "new", name: "New", limit: 2, online: true }] };
  state.lanes = { workers: [{ id: "server", busy: 5 }, { id: "a", busy: 3 }, { id: "b", busy: 3 }] };
  const part = crewPart({ api: async () => told, ask: async () => told, toast() {}, saved: { say() {} }, visit() {} });
  body.append(part.element);
  part.update();
  assert.equal(part.element.querySelectorAll(".wk-use").length, 0);
  await settled();
  const uses = () => part.element.querySelectorAll(".wk-use");
  const bars = () => uses().map((each) => each.querySelector(".set-meter")?.children[0]);
  assert.deepEqual(uses().map((each) => each.textContent), ["5 in use", "3 of 4 in use", "3 of 2 in use", "0 of 2 in use"]);
  assert.deepEqual(bars().map((bar) => bar && [bar.style.width, bar.classList.contains("high")]), [undefined, ["75%", false], ["100%", true], ["2%", false]]);
  const still = uses()[1];
  part.update();
  assert.equal(uses()[1], still);
  state.lanes = { workers: [{ id: "a", busy: 4 }] };
  part.update();
  assert.equal(uses()[1].textContent, "4 of 4 in use");
  assert.ok(bars()[1].classList.contains("high"));
  part.destroy();
  state.lanes = {};
});

test("the use of a worker comes with the list, so a change the board's news missed is shown", async () => {
  state.lanes = { workers: [{ id: "a", busy: 0 }] };
  const told = { workers: [{ id: "a", name: "Mac", limit: 4, online: true }], lanes: { workers: [{ id: "a", busy: 2 }] } };
  const part = crewPart({ api: async () => told, ask: async () => told, toast() {}, saved: { say() {} }, visit() {} });
  body.append(part.element);
  await settled();
  assert.equal(part.element.querySelector(".wk-use").textContent, "2 of 4 in use");
  assert.equal(state.lanes, told.lanes);
  part.destroy();
  const newer = { workers: [{ id: "a", busy: 3 }] };
  const late = crewPart({ api: async () => ((state.lanes = newer), told), ask: async () => told, toast() {}, saved: { say() {} }, visit() {} });
  await settled();
  late.destroy();
  assert.equal(late.element.querySelector(".wk-use").textContent, "3 of 4 in use");
  state.lanes = {};
});

test("a new key is shown once and deleted after a confirmation", async () => {
  const sent = [];
  const root = element("main");
  body.append(root);
  const ask = async (method, path, given) => {
    sent.push([method, path, given]);
    if (path.endsWith("/end")) return { keys: [] };
    return { keys: [{ id: "k", name: "Robot", at: 0 }], ...(method === "POST" ? { key: "secret" } : {}) };
  };
  mountKeys(root, { ask, toast() {}, back() {} });
  await settled();
  assert.ok(!root.textContent.includes("secret"));
  assert.ok(root.textContent.includes("https://b.test/mcp"));
  root.querySelectorAll(".btn").find((each) => each.textContent === "New key").click();
  body.querySelector(".key-form").querySelector(".input").value = " Robot ";
  body.querySelector(".key-form").dispatchEvent(new Event("submit", { cancelable: true }));
  await settled();
  assert.deepEqual(sent[1], ["POST", "/api/keys", { name: "Robot" }]);
  assert.equal(body.querySelector(".dlg"), null);
  assert.ok(root.textContent.includes("secret"));
  const now = performance.now;
  root.querySelectorAll(".icon-btn").at(-1).click();
  body.querySelector(".sel-row").click();
  assert.equal(sent.length, 2);
  performance.now = () => now.call(performance) + 1000;
  body.querySelector(".sel-row").click();
  performance.now = now;
  await settled();
  assert.deepEqual(sent[2], ["POST", "/api/keys/end", { id: "k" }]);
  assert.ok(!root.textContent.includes("secret"));
});
