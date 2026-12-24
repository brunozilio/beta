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
const { choices, chosenOf, placeOf, roomSaid } = await import("../page/workers.js");
const { commandFor, crewPart, nextLimit, sizeSaid } = await import("../page/crew.js");
const { mountKeys } = await import("../page/keys.js");
const { brand } = await import("../page/brand.js");
const { waitsOf } = await import("../page/waiting.js");
const { viewOf } = await import("../page/cardview.js");
brand.name = "beta";

const lanes = { workers: [{ id: "server", name: "", limit: 4, busy: 1, online: true }, { id: "a", name: "Mac", limit: 2, busy: 2, online: true }, { id: "b", name: "Old", limit: 2, busy: 0, online: false }] };
const settled = () => new Promise((done) => setImmediate(done));

test("a worker says how much room it has", () => {
  assert.deepEqual(lanes.workers.map(roomSaid), ["1 of 4 tasks", "Full, waits in the queue", "No connection"]);
  assert.equal(roomSaid({ limit: null, busy: 9, online: true }), "Free");
});

test("a task names where it runs, and one with no place is on the central server", () => {
  assert.equal(placeOf({ place: { id: "a", name: "Mac" } }, lanes), "Mac");
  assert.equal(placeOf({ place: { id: "gone", name: "Left" } }, lanes), "Left");
  assert.equal(placeOf({}, lanes), "Central server");
});

test("the choice is automatic until a connected worker is picked", () => {
  state.lanes = lanes;
  assert.equal(chosenOf({ worker: "gone" }, lanes), "auto");
  assert.equal(chosenOf(null, lanes, "a"), "a");
  const rows = choices({ worker: "a" }, "", () => {});
  assert.deepEqual(rows.map((row) => [row.label, row.on]), [["Automatic", false], ["Central server", false], ["Mac", true], ["Old", false]]);
});

test("a task whose worker is lost waits in the inbox once per loss and on its card", () => {
  const card = { id: "c", state: "running", column: "working", items: [], place: { id: "a", name: "Mac" }, away: { at: 5 } };
  assert.deepEqual(waitsOf(card).map(({ kind, key }) => [kind, key]), [["worker", "c:worker:5"]]);
  assert.equal(viewOf(card).lead, "Waiting for Mac");
  assert.equal(waitsOf({ ...card, away: null }).length, 0);
});

test("a worker's row shows its size, and its limit stays from one to eight", () => {
  assert.equal(sizeSaid({ cores: 8, memory: 128 * 1024 ** 3 }), "Processor – 8 cores · Memory – 128 GB");
  assert.equal(sizeSaid({ cores: 8 }), "Processor – 8 cores");
  assert.deepEqual([nextLimit({ id: "a", limit: 1 }, -1), nextLimit({ id: "a", limit: 8 }, 1), nextLimit({ id: "server", limit: 8 }, 1)], [1, 8, 0]);
  assert.equal(commandFor("https://b.test"), "beta worker connect https://b.test");
});

test("a worker is disconnected only once it is confirmed, and the central server never", async () => {
  const sent = [];
  const told = { workers: [{ id: "server", limit: 4, online: true, cores: 2 }, { id: "a", name: "Mac", limit: 2, online: true, cores: 8, memory: 1024 ** 3, processor: 34 }] };
  const part = crewPart({ api: async () => told, ask: async (...given) => (sent.push(given), { workers: told.workers.slice(0, 1) }), toast() {}, saved: { say() {} }, visit() {} });
  body.append(part.element);
  await settled();
  const ends = () => part.element.querySelectorAll(".wk-end").filter((each) => each.tagName.toLowerCase() === "button");
  assert.equal(ends().length, 1);
  ends()[0].dispatchEvent(new Event("click"));
  assert.equal(sent.length, 0);
  ends()[0].dispatchEvent(new Event("click"));
  await settled();
  assert.deepEqual(sent, [["DELETE", "/api/server/workers", { worker: "a" }]]);
  assert.equal(ends().length, 0);
  part.destroy();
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
  root.querySelector(".input").value = " Robot ";
  root.querySelector(".key-form").dispatchEvent(new Event("submit", { cancelable: true }));
  await settled();
  assert.deepEqual(sent[1], ["POST", "/api/keys", { name: "Robot" }]);
  assert.ok(root.textContent.includes("secret"));
  const end = () => root.querySelectorAll(".btn").find((each) => ["Delete", "Confirm"].includes(each.textContent));
  end().dispatchEvent(new Event("click"));
  assert.equal(sent.length, 2);
  end().dispatchEvent(new Event("click"));
  await settled();
  assert.deepEqual(sent[2], ["POST", "/api/keys/end", { id: "k" }]);
});
