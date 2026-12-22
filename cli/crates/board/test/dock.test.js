import assert from "node:assert/strict";
import { test } from "node:test";
import { actionsFor, chipOf, facing, followed, marked, placeOf, placeholderOf, sentNote, stageOf, toneOf } from "../page/dock.js";

const card = (more = {}) => ({ id: "c", key: "CHK-1", title: "Refund", column: "working", state: "idle", project: "p", worktree: "/w", repo: "/r", pull: null, items: [], ...more });
const known = (id) => ["a", "b"].includes(id);

test("on a task or its review the dock aims at that task, in a split at the pane in focus, and elsewhere at nothing", () => {
  assert.equal(facing({ name: "board" }, known), null);
  assert.deepEqual(facing({ name: "card", panes: [{ look: "activity", id: "a" }], at: 0 }, known), { id: "a", review: false });
  assert.deepEqual(facing({ name: "card", panes: [{ look: "activity", id: "a" }, { look: "review", id: "b" }], at: 1 }, known), { id: "b", review: true });
  assert.equal(facing({ name: "card", panes: [{ look: "activity", id: "a" }, { look: "", id: "" }], at: 1 }, known), null);
  assert.equal(facing({ name: "card", panes: [{ look: "activity", id: "gone" }], at: 0 }, known), null);
});

test("every screen without a task shares one place, so a task picked there stays picked while moving between them", () => {
  assert.equal(placeOf({ name: "board" }, known), placeOf({ name: "inbox" }, known));
  assert.notEqual(placeOf({ name: "card", panes: [{ look: "activity", id: "a" }], at: 0 }, known), placeOf({ name: "card", panes: [{ look: "review", id: "a" }], at: 0 }, known));
});

test("on the inbox the dock follows the task of the selected item, and a selection with no task or a gone one follows nothing", () => {
  assert.equal(followed({ name: "inbox", task: "a" }, known), "a");
  assert.equal(followed({ name: "inbox", task: "" }, known), "");
  assert.equal(followed({ name: "inbox", task: "gone" }, known), "");
  assert.equal(followed({ name: "board", task: "a" }, known), "");
  assert.notEqual(placeOf({ name: "inbox", task: "a" }, known), placeOf({ name: "inbox", task: "b" }, known));
  assert.notEqual(placeOf({ name: "inbox", task: "a" }, known), placeOf({ name: "board" }, known));
});

test("the slash actions are only those the task can take now", () => {
  assert.deepEqual(actionsFor(null), []);
  assert.deepEqual(actionsFor(card({ column: "backlog", worktree: "" })), ["plan"]);
  assert.deepEqual(actionsFor(card({ column: "backlog", project: "", worktree: "" })), []);
  assert.deepEqual(actionsFor(card({ state: "running" })), ["stop"]);
  assert.deepEqual(actionsFor(card()), ["pull"]);
  assert.deepEqual(actionsFor(card({ pull: { number: 4 } })), []);
  assert.deepEqual(actionsFor(card({ trees: [] })), []);
});

test("the field says what sending does: a new task, a note on a review, a queued message or a message", () => {
  assert.equal(placeholderOf({ card: null }, "Beta"), "Describe a task");
  assert.equal(placeholderOf({ card: card(), review: true }, "Beta"), "Note for Beta");
  assert.equal(placeholderOf({ card: card(), running: true }, "Beta"), "Queue a message");
  assert.equal(placeholderOf({ card: card() }, "Beta"), "Message Beta");
  assert.equal(placeholderOf({ card: card(), reply: true, running: true }, "Beta"), "Reply to CHK-1");
  assert.equal(placeholderOf({ card: card({ key: "" }), reply: true }, "Beta"), "Reply to Refund");
  assert.equal(placeholderOf({ card: null, reply: true }, "Beta"), "Describe a task");
});

test("a task is marked by its stage and by whether it waits or failed, and named by its key", () => {
  assert.equal(stageOf(card({ column: "backlog" })), "brief");
  assert.equal(stageOf(card({ column: "review", pull: { state: "MERGED" } })), "shipped");
  assert.equal(toneOf(card({ state: "waiting" })), "need");
  assert.equal(toneOf(card({ state: "failed" })), "fail");
  assert.equal(toneOf(null), "");
  assert.equal(toneOf(card({ column: "review", pull: { state: "OPEN" } })), "need");
  assert.deepEqual(chipOf(card(), false), { pull: false, label: "CHK-1" });
  assert.deepEqual(chipOf(card({ pull: { number: 12 } }), true), { pull: true, label: "#12" });
  assert.deepEqual(chipOf(card({ key: "" }), true), { pull: false, label: "Refund" });
  assert.equal(sentNote(card(), false), "Sent to CHK-1");
  assert.equal(sentNote(card(), true), "Queued for CHK-1");
});

test("files, known agents and known commands are marked in what is typed, and nothing else", () => {
  const words = (word) => word.startsWith("#") || word === "@reviewer" || word === "/review";
  assert.deepEqual(marked("see #src/a.rs and @reviewer", words), ["see ", { mark: "#src/a.rs" }, " and ", { mark: "@reviewer" }]);
  assert.deepEqual(marked("/review a/b @nobody", words), [{ mark: "/review" }, " a/b @nobody"]);
  assert.deepEqual(marked("", words), []);
});
