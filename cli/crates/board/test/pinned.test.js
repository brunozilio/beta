import assert from "node:assert/strict";
import { test } from "node:test";
import { keepPlace, nearby } from "../page/pinned.js";

function column(heights, scrollTop) {
  const scroller = { scrollTop, getBoundingClientRect: () => ({ top: 0, bottom: 100 }) };
  const inner = {};
  const lay = (now) => {
    let from = 0;
    inner.children = Object.entries(now).map(([id, height]) => {
      const start = from;
      from += height;
      return { dataset: { item: `${id}:0` }, getBoundingClientRect: () => ({ top: start - scroller.scrollTop, bottom: start + height - scroller.scrollTop }) };
    });
  };
  inner.querySelectorAll = () => inner.children;
  lay(heights);
  return { scroller, inner, lay };
}

test("what is being read stays where it is when something above it folds", () => {
  const { scroller, inner, lay } = column({ a: 200, b: 200, c: 200 }, 250);
  keepPlace(scroller, inner, () => lay({ a: 40, b: 200, c: 200, d: 200 }));
  assert.equal(scroller.scrollTop, 90);
});

test("the next thing in sight holds the place when the first one is gone", () => {
  const { scroller, inner, lay } = column({ a: 200, b: 100, c: 200 }, 250);
  keepPlace(scroller, inner, () => lay({ a: 200, c: 200 }));
  assert.equal(scroller.scrollTop, 150);
});

test("only what is on screen is near", () => {
  const { scroller, inner } = column({ a: 200, b: 100, c: 200, d: 50 }, 210);
  assert.deepEqual([...nearby(scroller, inner, ".tl-edit")], ["b", "c"]);
});
