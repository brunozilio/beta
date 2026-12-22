import assert from "node:assert/strict";
import { test } from "node:test";
import { asideFold, asideOf, counter, slideIn } from "../page/aside.js";

const card = (more = {}) => ({ worktree: "/w/t", added: 0, removed: 0, pull: null, ...more });
const doc = (diff, diffError = "") => ({ diff, diffError });

test("the right column is there only for changes, or for the figures of a pull request", () => {
  assert.equal(asideOf(null, doc(null), true), "");
  assert.equal(asideOf(card(), doc(""), true), "");
  assert.equal(asideOf(card(), doc("diff --git a/x b/x"), false), "files");
  assert.equal(asideOf(card({ pull: { state: "MERGED" } }), doc(""), true), "facts");
  assert.equal(asideOf(card({ pull: { state: "MERGED" } }), doc(""), false), "");
});

test("before the changes are read, the card's own figures or a failure decide", () => {
  assert.equal(asideOf(card(), doc(null), true), "");
  assert.equal(asideOf(card({ added: 3 }), doc(null), false), "files");
  assert.equal(asideOf(card(), doc(null, "gone"), false), "files");
  assert.equal(asideOf(card(), doc("", "gone"), false), "");
  assert.equal(asideOf(card({ worktree: "", added: 3 }), doc(null), false), "");
});

test("the column slides in while the conversation glides from where it was, and not under reduced motion", () => {
  const run = (still) => {
    let left = 400;
    const moves = [];
    const inner = { getBoundingClientRect: () => ({ left }), animate: (frames) => moves.push(frames[0].transform) };
    const side = { animate: () => moves.push("side") };
    slideIn({ inner, side, still }, () => (left = 380));
    return moves;
  };
  assert.deepEqual(run(false), ["translateX(20px)", "side"]);
  assert.deepEqual(run(true), []);
});

test("what the person chose for a task is kept for that task alone", () => {
  const kept = {};
  const store = { getItem: (key) => kept[key] ?? null, setItem: (key, value) => (kept[key] = value) };
  const look = { classList: { toggle: (name, on) => (look[name] = on) } };
  let heard = 0;
  const fold = (id) => asideFold(id, () => look, () => (heard += 1), store);
  const first = fold("a");
  assert.deepEqual([first.shut(), first.chosen()], [false, false]);
  first.onShut(true);
  assert.deepEqual([fold("a").shut(), fold("b").shut(), look.shut, look.inert, heard], [true, false, true, true, 1]);
  first.onShut(false);
  assert.deepEqual([fold("a").chosen(), fold("b").chosen()], [true, false]);
  for (let at = 0; at < 150; at += 1) fold(`t${at}`).onShut(true);
  assert.equal(JSON.parse(kept["board.aside"]).length, 100);
});

test("the changes are counted in files and lines, and none is nothing", () => {
  const figures = counter();
  const diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,1 +1,2 @@\n-a\n+b\n+c\n";
  assert.deepEqual(figures(diff), { files: 1, added: 2, removed: 1 });
  assert.equal(figures(diff), figures(diff));
  assert.equal(figures(""), null);
  assert.equal(figures(null), null);
});
