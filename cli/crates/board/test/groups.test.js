import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fold, folded } from "../page/folds.js";
import { groupsOf } from "../page/groups.js";
import { begun, noTasks } from "../page/starts.js";
import { fakeDom } from "./fakedom.js";

const who = { me: "ana", may: { approve: true, drive: true } };
const card = (id, column, more = {}) => ({ id, title: id, column, state: "idle", items: [], pull: null, owner: { id: "ana" }, ...more });
const named = (cards) => groupsOf(cards, who).map((group) => [group.id, group.cards.map((each) => each.id)]);
const memory = (kept = {}) => ({ getItem: (key) => kept[key] ?? null, setItem: (key, value) => (kept[key] = value) });

test("the task list puts each task in one group, in the order a person looks for them", () => {
  const cards = [
    card("shipped", "done"),
    card("draft", "backlog"),
    card("reviewed", "review", { pull: { state: "OPEN", checks: "failing" } }),
    card("idle", "working"),
    card("running", "review", { state: "running" }),
    card("plan", "planning", { state: "waiting" }),
    card("broken", "done", { state: "failed", items: [{ kind: "error", text: "no" }] }),
  ];
  assert.deepEqual(named(cards), [
    ["need", ["broken", "plan", "reviewed"]],
    ["work", ["running"]],
    ["paused", ["idle"]],
    ["drafts", ["draft"]],
    ["shipped", ["shipped"]],
  ]);
});

test("a group keeps its order while the tasks' activity and arrival order change", () => {
  const entered = (id, at, more = {}) => card(id, "working", { stays: [{ column: "working", at }], ...more });
  const tasks = [entered("one", 1, { state: "running" }), entered("two", 2, { state: "running" })];
  assert.deepEqual(named(tasks), [["work", ["two", "one"]]]);
  assert.deepEqual(named([{ ...tasks[0], updatedAt: 9 }, tasks[1]].reverse()), [["work", ["two", "one"]]]);
});

test("no task vanishes from the list, whatever its state, its column and whoever it waits on", () => {
  const cards = ["backlog", "planning", "working", "review", "done", "elsewhere"].flatMap((column) =>
    ["idle", "running", "waiting", "failed", "odd"].flatMap((state) => ["ana", "bia"].map((owner) => card(`${column}-${state}-${owner}`, column, { state, owner: { id: owner } }))),
  );
  const listed = groupsOf(cards, who).flatMap((group) => group.cards.map((each) => each.id));
  assert.deepEqual([...listed].sort(), cards.map((each) => each.id).sort());
});

test("what waits on someone else stands with the paused tasks, and an empty group is left out", () => {
  assert.deepEqual(named([card("theirs", "working", { state: "waiting", owner: { id: "bia" } })]), [["paused", ["theirs"]]]);
  assert.deepEqual(named([]), []);
});

test("shipped starts folded in both places, and each choice is remembered apart", () => {
  const store = memory();
  assert.deepEqual(["column:done", "tasks:shipped", "tasks:need"].map((name) => folded(name, store)), [true, true, false]);
  fold("column:done", false, store);
  fold("tasks:need", true, store);
  assert.deepEqual(["column:done", "tasks:shipped", "tasks:need"].map((name) => folded(name, store)), [false, true, true]);
  for (const broken of ["{", "null", "7", '{"column:done":"no"}']) assert.equal(folded("column:done", memory({ "board.folded": broken })), true);
});

test("a start begins the text, takes the place of another start and keeps what was written", () => {
  const words = ["Fix", "Add", "Clean up"];
  assert.equal(begun("", "Fix", words), "Fix ");
  assert.equal(begun("Fix ", "Add", words), "Add ");
  assert.equal(begun("Clean up the parser", "Fix", words), "Fix the parser");
  assert.equal(begun("the login", "Fix", words), "Fix the login");
  assert.equal(begun("Additional taxes", "Fix", words), "Fix Additional taxes");
});

test("the board is empty only once it is known, by the current squad's tasks", () => {
  const squads = [{ id: "pay" }, { id: "web" }];
  assert.equal(noTasks({ ready: false, cards: [], squad: "pay", squads }), false);
  assert.equal(noTasks({ ready: true, cards: [], squad: "pay", squads }), true);
  assert.equal(noTasks({ ready: true, cards: [{ project: "web" }], squad: "pay", squads }), true);
  assert.equal(noTasks({ ready: true, cards: [{ project: "pay" }], squad: "pay", squads }), false);
});

test("a pull request has the same tones in the sidebar and on the board", async () => {
  fakeDom();
  const { rowGlyph } = await import("../page/cardglyph.js");
  const { viewOf } = await import("../page/cardview.js");
  const sheet = (name) => readFileSync(new URL(`../page/${name}.css`, import.meta.url), "utf8");
  const tone = (css, selector) => css.split("\n").find((line) => line.split(" {")[0].split(", ").includes(selector))?.match(/[{;] ?color: ([^;]+);/)?.[1];
  for (const pull of [{ state: "OPEN", checks: "failing" }, { state: "OPEN", checks: "pending" }, { state: "OPEN", checks: "passing" }, { state: "MERGED" }, { state: "CLOSED" }]) {
    const each = card("x", "working", { pull });
    const view = viewOf(each, who);
    const row = rowGlyph(each, view).className.split(" ");
    assert.ok(row.includes(`g-${view.glyph}`) && row.includes(view.tone));
    const side = tone(sheet("shell"), `.row-glyph.g-pull.${view.tone}`) ?? tone(sheet("shell"), `.row-glyph.g-${view.glyph}`);
    const board = tone(sheet("board"), `.card-pull.${view.tone}`) ?? tone(sheet("board"), `.card-glyph.g-${view.glyph}`) ?? tone(sheet("board"), ".card-pull");
    assert.equal(side, board, view.tone);
  }
});

test("a task in the queue stands apart from the ones that work", () => {
  assert.deepEqual(named([card("queued", "working", { lane: { place: 1 } }), card("busy", "working", { state: "running" })]), [["work", ["busy"]], ["line", ["queued"]]]);
  assert.deepEqual(named([card("late", "working", { lane: { place: 2 }, createdAt: 9 }), card("next", "working", { lane: { place: 1 }, createdAt: 1 })]), [["line", ["next", "late"]]]);
});
