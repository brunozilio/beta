import assert from "node:assert/strict";
import { test } from "node:test";
import { progressOf, viewedOf } from "../page/inboxreview.js";
import { parse } from "../page/patch.js";
import { fingerprint } from "../page/reviewfiles.js";
import { inboxOf, moved, responsible, snoozeUntil, waitsOf, waitsOn } from "../page/waiting.js";

const NOW = 1_800_000_000_000;
const OPERATOR = { approve: true, drive: true, manage: false };
const APPROVER = { approve: true, drive: false, manage: false };
const VIEWER = { approve: false, drive: false, manage: false };

const card = (more = {}) => ({ id: "c1", title: "Refund", column: "planning", state: "idle", items: [], pull: null, planState: "none", owner: { id: "ana" }, assignee: null, updatedAt: NOW - 5000, ...more });
const ask = (kind, more = {}) => ({ id: `i-${kind}`, kind: "ask", ask: kind, status: "pending", asked: 3, at: NOW - 1000, ...more });

test("a pending question, permission, plan, open review and failure each wait with a key of their own", () => {
  assert.deepEqual(waitsOf(card({ items: [ask("question")] })).map((each) => [each.kind, each.key]), [["question", "c1:question:i-question"]]);
  assert.deepEqual(waitsOf(card({ items: [ask("permission")] })).map((each) => each.key), ["c1:permission:i-permission"]);
  const plan = { id: "p1", kind: "plan", plan: "# Plan", at: NOW - 2000 };
  assert.deepEqual(waitsOf(card({ planState: "pending", items: [plan] })).map((each) => [each.kind, each.key, each.at]), [["plan", "c1:plan:p1", NOW - 2000]]);
  assert.deepEqual(waitsOf(card({ planState: "pending", state: "running" })), []);
  const review = card({ column: "review", pull: { number: 7, state: "OPEN" } });
  assert.deepEqual(waitsOf(review).map((each) => each.key), ["c1:review:7"]);
  assert.deepEqual(waitsOf({ ...review, pull: { number: 7, state: "MERGED" } }), []);
  assert.deepEqual(waitsOf({ ...review, column: "working" }), []);
  const failed = card({ state: "failed", items: [{ id: "e1", kind: "error", text: "boom", at: NOW - 9 }] });
  assert.deepEqual(waitsOf(failed).map((each) => [each.kind, each.key]), [["failed", "c1:failed:e1"]]);
  assert.deepEqual(waitsOf(card()), []);
});

test("a task waits on its assignee, else its owner, else anyone; an approver sees every answer an approver may give", () => {
  const question = card({ items: [ask("question")] });
  const [wait] = waitsOf(question);
  assert.equal(responsible(question), "ana");
  assert.equal(waitsOn(question, wait, { me: "ana", may: OPERATOR }), true);
  assert.equal(waitsOn(question, wait, { me: "bia", may: OPERATOR }), false);
  const given = { ...question, assignee: { id: "bia", name: "Bia" } };
  assert.equal(waitsOn(given, wait, { me: "bia", may: OPERATOR }), true);
  assert.equal(waitsOn(given, wait, { me: "ana", may: OPERATOR }), false);
  assert.equal(waitsOn({ ...question, owner: null }, wait, { me: "cid", may: OPERATOR }), true);
  assert.equal(waitsOn(question, wait, { me: "cid", may: APPROVER }), true);
  assert.equal(waitsOn(question, wait, { me: "ana", may: VIEWER }), false);
  const failed = card({ state: "failed" });
  const [broke] = waitsOf(failed);
  assert.equal(waitsOn(failed, broke, { me: "ana", may: OPERATOR }), true);
  assert.equal(waitsOn(failed, broke, { me: "ana", may: APPROVER }), false);
  assert.equal(waitsOn(failed, broke, { me: "", may: OPERATOR }), false);
});

test("a task assigned to the agent waits on its owner for questions, plans, review and failure", () => {
  const agent = { id: "agent", name: "Beta" };
  for (const shape of [{ items: [ask("question")] }, { state: "failed" }, { column: "review", pull: { state: "OPEN", number: 4 } }]) {
    const given = card({ ...shape, assignee: agent });
    const [wait] = waitsOf(given);
    assert.equal(responsible(given), "ana");
    assert.equal(waitsOn(given, wait, { me: "ana", may: OPERATOR }), true);
    assert.equal(waitsOn(given, wait, { me: "bia", may: OPERATOR }), false);
  }
});

test("the inbox shows what waits newest first, unread until read, and snoozed or recently settled items as done", () => {
  const cards = [
    card({ id: "a", items: [ask("question", { at: NOW - 100 })] }),
    card({ id: "b", items: [ask("permission", { at: NOW - 50 })] }),
    card({ id: "c", state: "failed", items: [{ id: "e", kind: "error", text: "x", at: NOW - 10 }] }),
    card({ id: "d", planState: "accepted", items: [{ id: "p", kind: "plan" }] }),
    card({ id: "e", column: "done", pull: { number: 2, state: "MERGED" } }),
  ];
  const marks = {
    read: { "b:permission:i-permission": NOW - 1, "d:plan:p": NOW - 5, "e:review:2": NOW - 3, "gone:question:x": NOW, "d:plan:old": NOW - 8 * 24 * 3600 * 1000 },
    snoozed: { "c:failed:e": NOW + 60_000 },
  };
  const shown = inboxOf(cards, { me: "ana", may: OPERATOR, marks, now: NOW });
  assert.deepEqual(shown.open.map((each) => [each.key, each.unread]), [
    ["b:permission:i-permission", false],
    ["a:question:i-question", true],
  ]);
  assert.deepEqual(shown.done.map((each) => [each.key, each.done]), [
    ["c:failed:e", "snoozed"],
    ["e:review:2", "merged"],
    ["d:plan:p", "accepted"],
  ]);
  const woken = inboxOf(cards, { me: "ana", may: OPERATOR, marks, now: NOW + 60_000 });
  assert.equal(woken.open[0].key, "c:failed:e");
  assert.deepEqual(inboxOf(cards, { me: "ana", may: OPERATOR, marks: null, now: NOW }).open.length, 3);
});

test("snoozing lasts until the next morning at nine, today's when it is still night", () => {
  assert.equal(snoozeUntil(new Date(2026, 11, 18, 15, 30).getTime()), new Date(2026, 11, 19, 9).getTime());
  assert.equal(snoozeUntil(new Date(2026, 11, 31, 22).getTime()), new Date(2027, 0, 1, 9).getTime());
  assert.equal(snoozeUntil(new Date(2026, 11, 18, 2).getTime()), new Date(2026, 11, 18, 9).getTime());
});

test("j and k move through the list and stop at its ends", () => {
  const items = [{ key: "a" }, { key: "b" }, { key: "c" }];
  assert.equal(moved(items, "a", 1), "b");
  assert.equal(moved(items, "c", 1), "c");
  assert.equal(moved(items, "a", -1), "a");
  assert.equal(moved(items, "gone", 1), "a");
  assert.equal(moved([], "a", 1), null);
});

const file = (path, line) => `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1 +1 @@\n-old\n+${line}\n`;

test("a review's progress counts the clusters whose files were all viewed, or the files when there is no map", () => {
  const diff = file("a.js", "one") + file("b.js", "two") + file("c.js", "three");
  const map = { clusters: [{ name: "First", files: ["a.js", "b.js"] }, { name: "Second", files: ["c.js"] }] };
  const none = progressOf(diff, map, {});
  assert.deepEqual(none, { done: 0, all: 2, clusters: true });
  const files = progressOf(diff, null, {});
  assert.deepEqual(files, { done: 0, all: 3, clusters: false });
  assert.equal(progressOf("", map, {}), null);
});

test("a review's progress keeps only the files viewed as they are now", () => {
  const diff = file("a.js", "one") + file("b.js", "two") + file("c.js", "three");
  const [a, b, c] = parse(diff);
  const map = { clusters: [{ name: "First", files: ["a.js", "b.js"] }, { name: "Second", files: ["c.js"] }] };
  const viewed = { "a.js": fingerprint(a.text), "b.js": fingerprint(b.text), "c.js": "changed-since" };
  assert.deepEqual(progressOf(diff, map, viewed), { done: 1, all: 2, clusters: true });
  assert.deepEqual(progressOf(diff, null, { ...viewed, "c.js": fingerprint(c.text) }), { done: 3, all: 3, clusters: false });
});

test("the files viewed are read from the browser under the task's id, and nothing when unreadable", () => {
  const kept = { "board.review.viewed.t1": JSON.stringify({ "a.js": "p" }), "board.review.viewed.t2": "{" };
  const storage = { getItem: (key) => kept[key] ?? null };
  assert.deepEqual(viewedOf("t1", storage), { "a.js": "p" });
  assert.deepEqual(viewedOf("t2", storage), {});
  assert.deepEqual(viewedOf("t3", storage), {});
});

test("a failure that is over says what is true now", () => {
  const now = (more) => {
    const cards = [card({ id: "f", items: [], ...more })];
    return inboxOf(cards, { me: "ana", may: OPERATOR, marks: { read: { "f:failed:e": NOW - 1 } }, now: NOW }).done[0].done;
  };
  assert.equal(now({ state: "running" }), "recovered");
  assert.equal(now({ column: "done", state: "idle", pull: { number: 1, state: "MERGED" } }), "merged");
  assert.equal(now({ column: "review", state: "idle", pull: { number: 1, state: "CLOSED" } }), "closed");
  assert.equal(now({ state: "idle" }), "fixed");
});
