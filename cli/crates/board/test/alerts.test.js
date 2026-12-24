import assert from "node:assert/strict";
import { test } from "node:test";
import { asked, countOn, keepAlert, newsOf, readAlerts } from "../page/alertnews.js";

const shelf = (text = null) => {
  const held = { text };
  return { getItem: () => held.text, setItem: (_name, value) => (held.text = value) };
};

test("the alerts a browser keeps are read whole, the usual ones in place of what is missing or broken", () => {
  assert.deepEqual(readAlerts(shelf()), { turn: true, fail: true, done: false, notify: false, sound: false, count: true });
  assert.deepEqual(readAlerts(shelf("{")), readAlerts(shelf()));
  const store = shelf('{"turn":"yes","done":true}');
  assert.deepEqual([readAlerts(store).turn, readAlerts(store).done], [true, true]);
  keepAlert("count", false, store);
  assert.deepEqual([readAlerts(store).count, readAlerts(store).done], [false, true]);
  assert.deepEqual([countOn({ count: true }, 2), countOn({ count: true }, 0), countOn({ count: false }, 2)], [true, false, false]);
});

test("only what began to wait since the last look is news, and nothing is on the first", () => {
  const card = (id, column = "working") => ({ id, column, owner: { id: "ana" } });
  const wait = (key, kind) => ({ key, kind, card: card("a") });
  const first = newsOf(null, { items: [wait("a:plan", "plan")], cards: [card("a"), card("b"), card("c", "done")], me: "ana" });
  assert.deepEqual(first.news, []);
  const next = newsOf(first.seen, { items: [wait("a:plan", "plan"), wait("a:failed", "failed"), wait("a:question", "question")], cards: [card("a"), card("b", "done"), card("c", "done"), { ...card("d", "done") }], me: "ana" });
  assert.deepEqual(next.news.map((each) => [each.kind, each.key]), [["fail", "a:failed"], ["turn", "a:question"], ["done", "b:done"]]);
  assert.deepEqual(newsOf(next.seen, { items: [wait("a:plan", "plan")], cards: [card("b", "done")], me: "ana" }).news, []);
  const other = newsOf(first.seen, { items: [], cards: [{ ...card("b", "done"), owner: { id: "bia" } }], me: "ana" });
  assert.deepEqual(other.news, []);
});

test("a browser without notifications is told apart from one that was not asked", () => {
  assert.equal(asked({}), "none");
  assert.equal(asked({ Notification: Object.assign(function Notification() {}, { permission: "default" }) }), "default");
});
