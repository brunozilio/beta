import assert from "node:assert/strict";
import { test } from "node:test";
import { asideOf, slideIn } from "../page/aside.js";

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
