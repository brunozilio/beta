import assert from "node:assert/strict";
import { test } from "node:test";
import { createFollow } from "../page/follow.js";

function column(whole, seen = 100) {
  let at = 0;
  const scroller = {
    clientHeight: seen,
    scrollHeight: whole,
    get scrollTop() {
      return at;
    },
    set scrollTop(value) {
      at = Math.max(0, Math.min(value, this.scrollHeight - seen));
    },
  };
  const follow = createFollow(scroller);
  const grow = (by) => {
    scroller.scrollHeight += by;
    scroller.scrollTop = at;
    follow.settle();
  };
  const scroll = (to) => {
    scroller.scrollTop = to;
    follow.heard();
  };
  return { scroller, follow, grow, scroll, turn: (by) => follow.turn(() => {}, () => by) };
}

test("opening a row in a short conversation keeps following what comes next", () => {
  const { scroller, grow, turn } = column(60);
  scroller.scrollHeight = 100;
  turn(0);
  grow(50);
  assert.equal(scroller.scrollTop, 50);
});

test("a row that opens at the end does not move the page, and the next message is followed", () => {
  const { scroller, follow, grow, turn } = column(300);
  follow.settle();
  assert.equal(scroller.scrollTop, 200);
  turn(40);
  grow(20);
  grow(20);
  assert.equal(scroller.scrollTop, 200);
  grow(30);
  assert.equal(scroller.scrollTop, 270);
});

test("a tall opened row holds the page while it is read, and closing it follows again", () => {
  const { scroller, follow, grow, turn } = column(300);
  follow.settle();
  turn(500);
  grow(50);
  grow(450);
  grow(120);
  assert.equal(scroller.scrollTop, 200);
  assert.ok(follow.on());
  turn(-500);
  grow(-100);
  assert.equal(scroller.scrollTop, 200);
  grow(-400);
  assert.equal(scroller.scrollTop, 200);
  grow(40);
  assert.equal(scroller.scrollTop, 360);
});

test("only a scroll up stops following, and reaching the end starts it again", () => {
  const { scroller, follow, grow, turn, scroll } = column(600);
  follow.settle();
  turn(500);
  grow(500);
  scroll(600);
  assert.ok(follow.on());
  scroll(350);
  assert.ok(!follow.on());
  turn(-500);
  grow(-500);
  assert.equal(scroller.scrollTop, 350);
  assert.ok(!follow.on());
  scroll(500);
  grow(50);
  assert.equal(scroller.scrollTop, 550);
});
