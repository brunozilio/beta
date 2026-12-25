import assert from "node:assert/strict";
import { test } from "node:test";
import { fixingOf, passed, pullNext, pullsOf, troubleOf } from "../page/pulls.js";
import { inboxOf } from "../page/waiting.js";

const opened = { id: "o", kind: "pull", event: "opened", by: { id: "ana", name: "Ana" } };
const card = (pull, more = {}) => ({ id: "c", column: "review", state: "idle", base: "origin/main", owner: { id: "ana" }, updatedAt: 1, items: [opened], pull: { number: 7, state: "OPEN", mergeable: "MERGEABLE", checks: "", ...pull }, ...more });

test("from unknown to merged, the pull request says one next thing at a time", () => {
  const next = (pull, more) => pullNext(card(pull, more));
  assert.equal(next({ mergeable: "UNKNOWN" }), "unknown");
  assert.equal(next({ mergeable: "CONFLICTING", checks: "failing" }), "conflict");
  assert.equal(next({ mergeable: "CONFLICTING" }, { state: "running" }), "conflict");
  assert.equal(next({ mergeable: "CONFLICTING" }, { state: "running", fixing: { what: "conflict" } }), "fixing");
  assert.equal(next({ checks: "pending" }), "pending");
  assert.equal(next({ checks: "failing" }), "checks");
  assert.equal(next({ checks: "passing" }), "merge");
  assert.equal(next({ checks: "passing" }, { state: "waiting" }), "busy");
  assert.equal(next({ state: "MERGED" }), "");
});

test("one opened by itself asks for the review until it was read or approved", () => {
  const alone = card({}, { items: [{ ...opened, by: undefined }] });
  assert.equal(pullNext(alone), "review");
  assert.equal(pullNext(alone, { done: 3, all: 3 }), "merge");
  assert.equal(passed(card({ reviews: [{ by: "bia", state: "APPROVED" }] }, { items: [] })), true);
  assert.equal(fixingOf(card({}, { state: "failed", fixing: { what: "conflict" } })), "");
});

test("a clean reading ends the review of a low risk, and any other still calls a person until they read it", () => {
  const read = (needs, more = {}) => card({ checks: "passing" }, { gate: { print: "p" }, opinion: { id: "o", state: "done", print: "p", left: 0, findings: [], risk: { needs } }, ...more });
  const who = { me: "ana", may: { approve: true, drive: true }, marks: null, now: 5 };
  const waits = (each) => inboxOf([each], who).open.map((item) => item.kind);
  assert.equal(pullNext(read(false)), "merge");
  assert.equal(pullNext(read(true)), "review");
  assert.deepEqual([waits(read(false)), waits(read(true))], [["merge"], ["review"]]);
  assert.equal(pullNext(read(true, { gate: { print: "p", done: "p" } })), "merge");
  assert.equal(pullNext(read(true, { pull: null })), "opening");
  const older = read(true);
  delete older.opinion.risk;
  assert.equal(pullNext(older), "merge");
});

test("each repository brings its own pull request, and one in trouble is enough", () => {
  const trees = [{ name: "api", base: "origin/main", pull: { number: 1, state: "OPEN" } }, { name: "web", base: "origin/dev", pull: { number: 2, state: "OPEN", mergeable: "CONFLICTING" } }, { name: "docs", pull: null }];
  const both = card({}, { trees });
  assert.deepEqual(pullsOf(both).map((pull) => [pull.number, pull.repo, pull.base]), [[1, "api", "main"], [2, "web", "dev"]]);
  assert.equal(troubleOf(both), "conflict");
});

test("the inbox holds the conflict for whoever drives, until it is being fixed", () => {
  const who = { me: "ana", may: { approve: true, drive: true }, marks: null, now: 5 };
  const clash = card({ mergeable: "CONFLICTING" }, { items: [opened, { id: "k", kind: "pull", event: "conflict", at: 3 }] });
  const open = (each, given = who) => inboxOf([each], given).open.map((item) => item.key);
  assert.deepEqual(open(clash), ["c:conflict:k"]);
  assert.deepEqual(open(clash, { ...who, may: { approve: true, drive: false } }), []);
  assert.deepEqual(open({ ...clash, state: "running", fixing: { what: "conflict" } }), []);
  assert.deepEqual(open(card({ checks: "passing" })), ["c:merge:7"]);
  assert.deepEqual(open(card({ checks: "pending" })), []);
});
