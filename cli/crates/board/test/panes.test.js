import assert from "node:assert/strict";
import { test } from "node:test";
import { beside, chosen, closed, focused, opened, panesHash, placed, readPanes, settled, swapped, tasked } from "../page/layout.js";

const VIEWS = [
  { id: "activity", route: "task" },
  { id: "review", route: "review" },
];
const A = "00000000-0000-4000-8000-00000000000a";
const B = "00000000-0000-4000-8000-00000000000b";
const single = (id = A, look = "activity") => tasked({ panes: [{ look, id }] });
const looks = (view) => view.panes.map((pane) => `${pane.look}:${pane.id.slice(-1)}`);

test("the address keeps one task or two side by side, so a reload and a shared link open the same split", () => {
  assert.deepEqual(readPanes(`#/task/${A}`, VIEWS), [{ look: "activity", id: A }]);
  assert.deepEqual(readPanes(`#/review/${A}`, VIEWS), [{ look: "review", id: A }]);
  assert.deepEqual(readPanes(`#/task/${A}/review/${B}`, VIEWS), [{ look: "activity", id: A }, { look: "review", id: B }]);
  assert.deepEqual(readPanes(`#/task/${A}/choose`, VIEWS), [{ look: "activity", id: A }, { look: "", id: "" }]);
  assert.equal(readPanes("#/settings/audit", VIEWS), null);
  assert.equal(readPanes(`#/task/${A}/elsewhere`, VIEWS), null);
  const split = beside(single(), "review", B);
  assert.equal(panesHash(split, VIEWS), `#/task/${A}/review/${B}`);
  assert.deepEqual(readPanes(panesHash(split, VIEWS), VIEWS), split.panes);
  assert.equal(panesHash(chosen(single()), VIEWS), `#/task/${A}/choose`);
});

test("opening beside keeps the first pane, puts the other in the second and makes it the active one", () => {
  const split = beside(single(), "review", A);
  assert.deepEqual(looks(split), ["activity:a", "review:a"]);
  assert.equal(split.at, 1);
  assert.deepEqual(looks(beside(split, "activity", B)), ["activity:a", "activity:b"]);
  assert.deepEqual(looks(beside(single(), "activity", A)), ["activity:a"]);
});

test("the active pane names the task the rest of the page follows", () => {
  const split = beside(single(), "activity", B);
  assert.equal(split.id, B);
  assert.equal(focused(split, 0).id, A);
  assert.equal(focused(single(), 1).at, 0);
});

test("closing a pane leaves the other alone, and moving swaps the sides keeping the active pane", () => {
  const split = beside(single(), "review", B);
  assert.deepEqual(looks(closed(split, 1)), ["activity:a"]);
  assert.deepEqual(looks(closed(split, 0)), ["review:b"]);
  const moved = swapped(split);
  assert.deepEqual(looks(moved), ["review:b", "activity:a"]);
  assert.equal(moved.at, 0);
});

test("a pane switched to what the other pane shows takes its place instead of showing it twice", () => {
  const split = beside(single(), "review", A);
  const same = placed(split, 0, { look: "review", id: A });
  assert.deepEqual(looks(same), ["review:a"]);
  assert.deepEqual(looks(placed(split, 1, { look: "review", id: B })), ["activity:a", "review:b"]);
});

test("a task opened from the board or the sidebar replaces the active pane of a split, and starts a single view otherwise", () => {
  const split = focused(beside(single(), "review", A), 0);
  assert.deepEqual(looks(opened(split, { name: "card", id: B })), ["activity:b", "review:a"]);
  assert.deepEqual(looks(opened({ name: "board" }, { name: "card", id: B })), ["activity:b"]);
  assert.deepEqual(looks(opened(split, { name: "card", panes: [{ look: "review", id: B }] })), ["review:b"]);
});

test("a pane whose task is gone closes, and with none left the board opens", () => {
  const split = beside(single(), "review", B);
  assert.deepEqual(looks(settled(split, (id) => id === A)), ["activity:a"]);
  assert.deepEqual(settled(split, () => false), { name: "board" });
  assert.deepEqual(looks(settled(chosen(single()), (id) => id === A)), ["activity:a", ":"]);
});
