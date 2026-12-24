import assert from "node:assert/strict";
import { test } from "node:test";
import { untilOf } from "../page/figures.js";
import { progressOf, viewedOf } from "../page/inboxreview.js";
import { parse } from "../page/patch.js";
import { fingerprint } from "../page/reviewfiles.js";
import { inboxOf, moved, nextOf, snoozeTimes, snoozeUntil, waitsOf, waitsOn } from "../page/waiting.js";

const NOW = 1_800_000_000_000;
const OPERATOR = { approve: true, drive: true, manage: false };
const APPROVER = { approve: true, drive: false, manage: false };
const VIEWER = { approve: false, drive: false, manage: false };

const card = (more = {}) => ({ id: "c1", title: "Refund", column: "planning", state: "idle", items: [], pull: null, planState: "none", owner: { id: "ana" }, updatedAt: NOW - 5000, ...more });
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

test("a task waits on who created it alone, or on anyone who may when it is nobody's", () => {
  const question = card({ items: [ask("question")] });
  const [wait] = waitsOf(question);
  assert.equal(waitsOn(question, wait, { me: "ana", may: OPERATOR }), true);
  assert.equal(waitsOn(question, wait, { me: "bia", may: OPERATOR }), false);
  assert.equal(waitsOn(question, wait, { me: "cid", may: APPROVER }), false);
  assert.equal(waitsOn({ ...question, assignee: { id: "bia", name: "Bia" } }, wait, { me: "bia", may: OPERATOR }), false);
  assert.equal(waitsOn({ ...question, owner: null }, wait, { me: "cid", may: APPROVER }), true);
  assert.equal(waitsOn(question, wait, { me: "ana", may: VIEWER }), false);
  assert.deepEqual(waitsOf(card({ state: "failed" })), []);
  const failed = card({ state: "failed", items: [{ id: "e", kind: "error", text: "no" }] });
  const [broke] = waitsOf(failed);
  assert.equal(waitsOn(failed, broke, { me: "ana", may: OPERATOR }), true);
  assert.equal(waitsOn(failed, broke, { me: "ana", may: APPROVER }), false);
  assert.equal(waitsOn(failed, broke, { me: "", may: OPERATOR }), false);
  assert.deepEqual(inboxOf([question], { me: "bia", may: OPERATOR, marks: { read: { [wait.key]: NOW }, snoozed: { [wait.key]: NOW + 1 } }, now: NOW }), { open: [], snoozed: [] });
});

test("the inbox shows what waits newest first, unread until read, apart from what is snoozed, and nothing already settled", () => {
  const cards = [
    card({ id: "a", items: [ask("question", { at: NOW - 100 })] }),
    card({ id: "b", items: [ask("permission", { at: NOW - 50 })] }),
    card({ id: "c", state: "failed", items: [{ id: "e", kind: "error", text: "x", at: NOW - 10 }] }),
    card({ id: "d", planState: "accepted", items: [{ id: "p", kind: "plan" }] }),
    card({ id: "e", column: "done", pull: { number: 2, state: "MERGED" } }),
    card({ id: "f", items: [ask("question", { at: NOW - 200 })] }),
  ];
  const marks = {
    read: { "b:permission:i-permission": NOW - 1, "d:plan:p": NOW - 5, "e:review:2": NOW - 3, "gone:question:x": NOW },
    snoozed: { "c:failed:e": NOW + 60_000, "f:question:i-question": NOW + 30_000, "e:review:2": NOW + 60_000 },
  };
  const shown = inboxOf(cards, { me: "ana", may: OPERATOR, marks, now: NOW });
  assert.deepEqual(shown.open.map((each) => [each.key, each.unread]), [
    ["b:permission:i-permission", false],
    ["a:question:i-question", true],
  ]);
  assert.deepEqual(shown.snoozed.map((each) => [each.key, each.until]), [
    ["f:question:i-question", NOW + 30_000],
    ["c:failed:e", NOW + 60_000],
  ]);
  const half = inboxOf(cards, { me: "ana", may: OPERATOR, marks, now: NOW + 30_000 });
  assert.deepEqual([half.open.at(-1).key, half.snoozed.map((each) => each.key)], ["f:question:i-question", ["c:failed:e"]]);
  const woken = inboxOf(cards, { me: "ana", may: OPERATOR, marks, now: NOW + 60_000 });
  assert.deepEqual([woken.open[0].key, woken.snoozed], ["c:failed:e", []]);
  assert.equal(inboxOf(cards, { me: "ana", may: OPERATOR, marks: null, now: NOW }).open.length, 4);
});

test("what comes back says the hour today, tomorrow by its name and any later day by its date", () => {
  const now = new Date(2026, 11, 31, 2);
  const at = (...when) => untilOf(new Date(...when).getTime(), now);
  assert.match(at(2026, 11, 31, 9), /^0?9:00/);
  assert.match(at(2027, 0, 1, 9), /^tomorrow, 0?9:00/);
  assert.match(at(2027, 0, 5, 9), /Tue.*Jan.*5.*0?9:00/);
});

test("the selection goes to the next item still waiting, else to the one before, else to the first or to none", () => {
  const items = (...keys) => keys.map((key) => ({ key }));
  const before = items("a", "b", "c", "d");
  assert.equal(nextOf(before, items("a", "b", "c", "d"), "b"), "b");
  assert.equal(nextOf(before, items("a", "c", "d"), "b"), "c");
  assert.equal(nextOf(before, items("a", "d"), "b"), "d");
  assert.equal(nextOf(before, items("new", "a", "b"), "d"), "b");
  assert.equal(nextOf(before, items("new"), "b"), "new");
  assert.equal(nextOf([], items("a", "b"), ""), "a");
  assert.equal(nextOf(before, [], "b"), "");
});

test("snoozing lasts until the next morning at nine, today's when it is still night", () => {
  assert.equal(snoozeUntil(new Date(2026, 11, 18, 15, 30).getTime()), new Date(2026, 11, 19, 9).getTime());
  assert.equal(snoozeUntil(new Date(2026, 11, 31, 22).getTime()), new Date(2027, 0, 1, 9).getTime());
  assert.equal(snoozeUntil(new Date(2026, 11, 18, 2).getTime()), new Date(2026, 11, 18, 9).getTime());
});

test("an item is snoozed for an hour, until the afternoon only in the morning, or until tomorrow", () => {
  const at = (hour) => snoozeTimes(new Date(2026, 11, 18, hour).getTime()).map((each) => each.id);
  assert.deepEqual([at(9), at(12), at(20), at(3)], [["hour", "afternoon", "tomorrow"], ["hour", "tomorrow"], ["hour", "tomorrow"], ["hour", "tomorrow"]]);
  const morning = snoozeTimes(new Date(2026, 11, 18, 9).getTime());
  assert.deepEqual(morning.map((each) => each.until), [new Date(2026, 11, 18, 10).getTime(), new Date(2026, 11, 18, 14).getTime(), new Date(2026, 11, 19, 9).getTime()]);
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
