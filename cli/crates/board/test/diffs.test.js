import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";

const app = `data:text/javascript,${encodeURIComponent("export const state = { docs: {} }; export const mayOn = () => state.may || {}; export const api = (...asked) => globalThis.answer(...asked);")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { docOf, loadDiff } = await import("../page/diffs.js");

function server() {
  const waiting = [];
  globalThis.answer = () => new Promise((resolve, reject) => waiting.push({ resolve, reject }));
  return waiting;
}

test("two panes asking for one task's changes share the request and both hear when it arrives", async () => {
  const waiting = server();
  const activity = loadDiff("a", true);
  const review = loadDiff("a");
  assert.equal(waiting.length, 1);
  waiting[0].resolve({ diff: "one", map: null });
  assert.deepEqual(await Promise.all([activity, review]), [true, true]);
  assert.equal(docOf("a").diff, "one");
  assert.equal(await loadDiff("a"), false);
  assert.equal(waiting.length, 1);
});

test("changes asked for again while a request is under way are read once more after it", async () => {
  const waiting = server();
  const first = loadDiff("b", true);
  const again = [loadDiff("b", true), loadDiff("b", true)];
  assert.equal(waiting.length, 1);
  waiting[0].resolve({ diff: "before" });
  await first;
  await new Promise(setImmediate);
  assert.equal(waiting.length, 2);
  waiting[1].resolve({ diff: "after" });
  assert.deepEqual(await Promise.all(again), [true, true]);
  assert.equal(docOf("b").diff, "after");
});

test("a refused request tells everyone who waited and leaves the next one free to ask", async () => {
  const waiting = server();
  const both = [loadDiff("c", true), loadDiff("c")];
  waiting[0].reject(new Error("offline"));
  assert.deepEqual(await Promise.all(both), [true, true]);
  assert.equal(docOf("c").diffError, "offline");
  loadDiff("c", true);
  assert.equal(waiting.length, 2);
});
