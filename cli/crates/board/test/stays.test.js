import assert from "node:assert/strict";
import { test } from "node:test";
import { viewOf } from "../page/cardview.js";
import { lateFor, lateOf, lateSaid, movedStays, settled, sinceOf, stayed, usualOf } from "../page/stays.js";

const NOW = 1_800_000_000_000;
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const ana = { me: "ana", may: { approve: true, drive: true } };

const passed = (column, minutes, ago = DAY) => ({ stays: [{ column, at: NOW - ago - minutes * MINUTE, left: NOW - ago }] });
const card = (more = {}) => ({ id: "c", column: "review", state: "idle", items: [], pull: null, owner: { id: "ana" }, stays: [{ column: "review", at: NOW - 3 * HOUR }], ...more });
const usual = new Map([["review", 40 * MINUTE], ["backlog", 3 * MINUTE], ["done", MINUTE]]);
const late = (more, who = ana, now = NOW) => {
  const given = card(more);
  return lateOf(given, viewOf(given, who), usual, now);
};

test("a stage's usual time is the median of the finished passes through it, once there are five", () => {
  const four = [10, 20, 30, 600].map((minutes) => passed("review", minutes));
  assert.equal(usualOf(four, NOW).size, 0);
  assert.equal(usualOf([...four, passed("review", 40)], NOW).get("review"), 30 * MINUTE);
  assert.equal(usualOf([...four, passed("review", 40), passed("review", 50)], NOW).get("review"), 35 * MINUTE);
});

test("a pass under a minute, one older than thirty days, an open one and Shipped are left out", () => {
  const enough = (each) => usualOf([10, 20, 30, 40].map((minutes) => passed(each.stays[0].column, minutes)).concat(each), NOW).size;
  assert.equal(enough(passed("working", 50)), 1);
  assert.equal(enough(passed("working", 0.5)), 0);
  assert.equal(enough(passed("working", 50, 31 * DAY)), 0);
  assert.equal(enough({ stays: [{ column: "working", at: NOW - HOUR }] }), 0);
  assert.equal(enough(passed("done", 50)), 0);
  assert.equal(usualOf([{}, { stays: null }, { stays: { version: 2 } }, { stays: [null, { at: "x" }] }], NOW).size, 0);
});

test("a card without a record, or whose record names another stage, has no time of its own", () => {
  assert.equal(sinceOf(card()), NOW - 3 * HOUR);
  assert.equal(sinceOf(card({ stays: undefined })), null);
  assert.equal(sinceOf(card({ column: "working" })), null);
  assert.equal(late({ stays: undefined }), null);
});

test("a card is late at twice the usual time and half an hour past it", () => {
  const after = (column, minutes) => Boolean(late({ column, stays: [{ column, at: NOW - minutes * MINUTE }] }));
  assert.deepEqual([79, 80].map((minutes) => after("review", minutes)), [false, true]);
  assert.deepEqual([32, 33].map((minutes) => after("backlog", minutes)), [false, true]);
  assert.equal(after("working", 9000), false);
  assert.equal(after("done", 9000), false);
});

test("only a card the viewer can act on or nobody is moving is late", () => {
  const asked = { state: "waiting", items: [{ kind: "ask", ask: "question", status: "pending", questions: [] }] };
  assert.ok(late());
  assert.ok(late(asked));
  assert.equal(late(asked, { ...ana, me: "bia" }), null);
  assert.equal(late({ state: "running" }), null);
  assert.ok(late({ pull: { state: "OPEN", checks: "failing" } }));
  assert.ok(late({ pull: { state: "OPEN", checks: "passing" } }, { ...ana, me: "bia" }));
  assert.equal(late({ pull: { state: "OPEN", checks: "pending" } }), null);
  assert.equal(late({ pull: { state: "MERGED" } }), null);
});

test("times are said in the largest units that still tell them apart", () => {
  assert.deepEqual([40 * MINUTE, 2 * HOUR, 99 * MINUTE, 14.4 * HOUR, 47 * HOUR, 60 * HOUR].map(stayed), ["40 min", "2h", "1h 39m", "14h", "47h", "2d"]);
  assert.equal(lateSaid(late()), "Idle for 3h");
  assert.equal(lateFor(late()), "3h");
  assert.equal(lateSaid(33 * MINUTE), "Idle for 33 min");
});

const move = (given, column, now) => ({ ...given, column, stays: movedStays(given, column, now) });

test("a move closes the open stay and opens the next one at the top", () => {
  const given = card({ stays: [{ column: "review", at: 1000 }] });
  assert.deepEqual(movedStays(given, "working", 5000), [{ column: "review", at: 1000, left: 5000 }, { column: "working", at: 5000 }]);
  assert.deepEqual(given.stays, [{ column: "review", at: 1000 }]);
  assert.deepEqual(movedStays(card({ stays: undefined }), "working", 5000), [{ column: "working", at: 5000 }]);
  assert.deepEqual(movedStays(given, "review", 5000), given.stays);
});

test("a move taken back within a minute puts the card back in its old place at once", () => {
  const old = card({ id: "old", stays: [{ column: "review", at: 1000 }] });
  const newer = card({ id: "newer", stays: [{ column: "review", at: 2000 }] });
  const away = move(old, "working", 100_000);
  const back = move(away, "review", 100_000 + MINUTE - 1);
  assert.deepEqual(back.stays, old.stays);
  assert.deepEqual(settled([back, newer]).map((each) => each.id), ["newer", "old"]);
  const late = move(away, "review", 100_000 + MINUTE);
  assert.equal(sinceOf(late), 100_000 + MINUTE);
  assert.deepEqual(settled([newer, late]).map((each) => each.id), ["old", "newer"]);
});

test("only the way back to the stage just left reopens its stay", () => {
  const away = move(card({ stays: [{ column: "review", at: 1000 }] }), "working", 100_000);
  assert.equal(sinceOf(move(away, "done", 101_000)), 101_000);
  const gap = { ...away, stays: [{ column: "review", at: 1000, left: 90_000 }, away.stays[1]] };
  assert.equal(sinceOf(move(gap, "review", 101_000)), 101_000);
});

test("the page's record forgets a stay in another stage and is bounded as the server's", () => {
  const strayed = card({ column: "working", stays: [{ column: "review", at: 1000 }] });
  assert.deepEqual(movedStays(strayed, "done", 5000), [{ column: "done", at: 5000 }]);
  let given = card({ stays: [{ column: "review", at: 0 }] });
  for (let turn = 1; turn <= 30; turn += 1) given = move(given, turn % 2 ? "working" : "review", turn * HOUR);
  assert.equal(given.stays.length, 20);
  assert.equal(sinceOf(given), 30 * HOUR);
});

test("the page's record never drops the first time the task shipped, as the server's", () => {
  let given = move(card({ stays: [{ column: "review", at: 0 }] }), "done", HOUR);
  for (let turn = 2; turn <= 42; turn += 1) given = move(given, ["done", "working", "review"][(turn - 1) % 3], turn * HOUR);
  assert.equal(given.stays.length, 20);
  assert.deepEqual(given.stays[0], { column: "done", at: HOUR, left: 2 * HOUR });
  assert.deepEqual([given.stays[1].at, sinceOf(given)], [24 * HOUR, 42 * HOUR]);
});
