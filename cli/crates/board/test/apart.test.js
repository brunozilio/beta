import assert from "node:assert/strict";
import { test } from "node:test";
import { PLAIN, lookClass, painted } from "../page/ansi.js";
import { apartOf, clock, jobOf, seenIn } from "../page/apart.js";
import { readTask, taskHash } from "../page/address.js";
import { knownBy } from "../page/background.js";

const NOW = 1_000_000;
const job = (id, more = {}) => ({ id, command: `cd /w/pay && make ${id}\nmore`, name: "", state: "running", at: NOW - 60_000, ...more });
const card = (jobs, more = {}) => ({ id: "c", column: "working", worktree: "/w", jobs, ...more });
const keys = (some, options = {}) => apartOf(some, { now: NOW, ...options }).map((each) => each.part.id);

test("what runs apart is listed by age, and what failed comes first until it is opened", () => {
  const jobs = [job("a"), job("b", { at: NOW - 90_000 }), job("c", { state: "ended", exit: 2, ended: NOW - 50_000 }), job("d", { state: "ended", exit: 0, ended: NOW - 1000 }), job("e", { state: "ended", exit: 0, ended: NOW - 9000 }), job("f", { state: "stopped", exit: -1, ended: NOW - 9000 })];
  assert.deepEqual(keys(card(jobs)), ["c", "b", "a", "d"]);
  const failed = apartOf(card(jobs), { now: NOW })[0];
  assert.deepEqual([failed.failed, failed.running, failed.name], [true, false, "make c"]);
  assert.deepEqual(keys(card(jobs), { seen: (key) => key === failed.key }), ["b", "a", "d"]);
  assert.deepEqual(keys(card(jobs, { column: "done" })), []);
  assert.deepEqual(keys({ id: "old", column: "working" }), []);
});

test("an id used again is the latest command, and what was opened is remembered", () => {
  const jobs = [job("a", { state: "ended", exit: 0, ended: 5 }), job("a", { at: 9 })];
  assert.equal(jobOf(card(jobs), "a").at, 9);
  const kept = {};
  const store = { getItem: (key) => kept[key] ?? null, setItem: (key, value) => (kept[key] = value) };
  seenIn(store).add("k");
  assert.ok(seenIn(store).has("k") && !seenIn(store).has("other"));
  kept["board.apart"] = "{";
  assert.equal(seenIn(store).has("k"), false);
});

test("the time is told as a clock", () => {
  assert.deepEqual([0, 59_999, 61_000, 3_725_000].map(clock), ["0:00", "0:59", "1:01", "1:02:05"]);
});

test("what is open beside the conversation has an address of its own", () => {
  const views = [{ id: "activity", route: "task" }, { id: "review", route: "review" }];
  const id = "00000000-0000-4000-8000-00000000000a";
  const view = { id, look: "activity", part: { kind: "job", id: "bg_12" } };
  assert.equal(taskHash(view, views), `#/task/${id}/job/bg_12`);
  assert.deepEqual(readTask(`#/task/${id}/job/bg_12`, views), view);
  assert.deepEqual(readTask(`#/task/${id}/agent/general_purpose-2`, views).part, { kind: "agent", id: "general_purpose-2" });
  assert.equal(readTask(`#/task/${id}/job/../x`, views), null);
  assert.equal(taskHash({ ...view, look: "review" }, views), `#/review/${id}`);
});

test("colours become classes, a line written over keeps its last words and other escapes are dropped", () => {
  const { parts, look } = painted("\u001b[1;32mok\u001b[0m plain \u001b[31mbad\u001b[K");
  assert.deepEqual(parts.map((part) => [part.text, lookClass(part.look)]), [["ok", "ansi-green ansi-bold"], [" plain ", ""], ["bad", "ansi-red"]]);
  assert.equal(lookClass(look), "ansi-red");
  assert.equal(lookClass(painted("more", look).parts[0].look), "ansi-red");
  assert.deepEqual(painted("10%\r50%\r100%\r").parts.map((part) => part.text), ["100%"]);
  assert.deepEqual(painted("\u001b]0;title\u0007a\u001b[2Jb").parts.map((part) => part.text), ["a", "b"]);
  assert.equal(lookClass(painted("\u001b[38;5;1mx\u001b[38;2;9;9;9my").parts[0].look), "ansi-red");
  assert.equal(painted("<b>&", PLAIN).parts[0].text, "<b>&");
});

test("a command's row knows how it ended even when the agent never read it", () => {
  const started = { id: "bg_1", last: true, state: "", exit: null, text: "", polling: false };
  assert.deepEqual([knownBy(started, { state: "ended", exit: 1, tail: "boom" })].map((each) => [each.state, each.exit, each.text]), [["exited", 1, "boom"]]);
  assert.equal(knownBy({ ...started, last: false }, { state: "ended", exit: 1 }).state, "");
  assert.equal(knownBy({ ...started, state: "running", text: "x" }, { state: "running" }).text, "x");
  assert.equal(knownBy(started, null), started);
});

test("a search in the background that found nothing is not a failure", () => {
  const job = (more) => apartOf({ id: "c", jobs: [{ id: "bg_1", command: "grep a b", state: "ended", exit: 1, at: 1, ended: 2, ...more }] }, { now: 3 })[0];
  assert.equal(job({}).failed, true);
  assert.equal(job({ quiet: "nothing" }).failed, false);
});
