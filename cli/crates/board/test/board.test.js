import assert from "node:assert/strict";
import { test } from "node:test";
import { AGENT, PRIORITIES, STAGES, columnsOf, droppable, hueOf, isAgent, pictures, priorityMarkup, priorityName, priorityOf, pullTitle, said, shownPerson, teamOf, viewOf } from "../page/cardview.js";

const card = (more = {}) => ({ id: "c", title: "Fix the form", column: "working", state: "idle", items: [], pull: null, ...more });
const glance = (each) => {
  const view = viewOf(card(each));
  return [view.kind, view.lead, view.glyph];
};

test("the columns carry the stage names while keeping the ids the server moves cards between", () => {
  assert.deepEqual(
    STAGES.map((spec) => [spec.id, spec.stage, spec.name()]),
    [
      ["backlog", "brief", "Brief"],
      ["planning", "plan", "Plan"],
      ["working", "build", "Build"],
      ["review", "review", "Review"],
      ["done", "shipped", "Shipped"],
    ],
  );
  assert.equal(STAGES[0].empty(), "Describe a task below");
  assert.equal(STAGES[2].empty, undefined);
});

test("a card that works, waits on a person or failed says so in a word or two with its glyph", () => {
  assert.deepEqual(glance({ state: "running" }), ["work", "Working", "work"]);
  assert.deepEqual(glance({ state: "waiting", items: [{ kind: "ask", ask: "permission", tool: "Bash", status: "pending" }] }), ["need", "Needs you", "wait"]);
  assert.deepEqual(glance({ state: "waiting", items: [{ kind: "ask", ask: "question", status: "pending" }] }), ["need", "Needs you", "ask"]);
  assert.deepEqual(glance({ state: "waiting" }), ["need", "Needs you", "wait"]);
  assert.deepEqual(glance({ state: "failed", items: [{ kind: "error", text: "timed out" }] }), ["fail", "Failed", "fail"]);
  assert.deepEqual(glance({ state: "failed" }), ["fail", "Stopped", "stop"]);
});

test("a card waiting on someone else says it asked or has a plan ready, with its time and without the dot", () => {
  const operator = { approve: true, drive: true };
  const question = { state: "waiting", owner: { id: "ana" }, items: [{ kind: "ask", ask: "question", status: "pending" }] };
  const seen = (more, me) => {
    const view = viewOf(card({ ...question, ...more }), { me, may: operator });
    return [view.kind, view.lead, view.glyph, view.unread, view.dated];
  };
  assert.deepEqual(seen({}, "ana"), ["need", "Needs you", "ask", true, false]);
  assert.deepEqual(seen({}, "bia"), ["idle", "Asked", "ask", false, true]);
  assert.deepEqual(seen({ assignee: { id: "bia", name: "Bia" } }, "bia"), ["need", "Needs you", "ask", true, false]);
  assert.deepEqual(seen({ items: [] }, "bia"), ["idle", "Plan ready", "", false, true]);
  assert.deepEqual(seen({ items: [{ kind: "ask", ask: "permission", status: "pending" }] }, "bia"), ["idle", "Asked", "wait", false, true]);
  assert.equal(viewOf(card({ state: "running" })).dated, true);
});

test("a pull request ready for review needs whoever drives the task, and is in review for everyone else", () => {
  const review = { column: "review", owner: { id: "ana" }, pull: { number: 7, state: "OPEN", checks: "passing" } };
  const seen = (more, me) => {
    const view = viewOf(card({ ...review, ...more }), { me, may: { approve: true, drive: true } });
    return [view.kind, view.lead, view.glyph, view.unread];
  };
  assert.deepEqual(seen({}, "ana"), ["need", "Needs you", "wait", true]);
  assert.deepEqual(seen({}, "bia"), ["idle", "In review", "pull", false]);
  assert.deepEqual(seen({ pull: { number: 7, state: "OPEN", checks: "failing" } }, "ana"), ["idle", "Checks failing", "pull", false]);
});

test("only a card that waits on a person carries the dot for something new", () => {
  assert.equal(viewOf(card({ state: "waiting" })).unread, true);
  for (const state of ["running", "failed", "idle"]) assert.equal(viewOf(card({ state })).unread, false);
});

test("a resting card's pull request decides its glyph and tone, its checks included", () => {
  const pulled = (pull) => {
    const view = viewOf(card({ pull: { number: 7, url: "https://x.example/7", ...pull } }));
    return [view.lead, view.glyph, view.tone];
  };
  assert.deepEqual(pulled({ state: "OPEN", checks: "passing" }), ["In review", "pull", "passing"]);
  assert.deepEqual(pulled({ state: "OPEN" }), ["In review", "pull", "passing"]);
  assert.deepEqual(pulled({ state: "OPEN", checks: "failing" }), ["Checks failing", "pull", "failing"]);
  assert.deepEqual(pulled({ state: "OPEN", checks: "pending" }), ["Checks running", "pull", "pending"]);
  assert.deepEqual(pulled({ state: "MERGED" }), ["Merged", "merged", "merged"]);
  assert.deepEqual(pulled({ state: "CLOSED" }), ["Closed", "closed", "closed"]);
  assert.deepEqual(glance({ state: "running", pull: { state: "OPEN", number: 7 } }), ["work", "Working", "work"]);
});

test("a resting card without a pull request is named by its column", () => {
  assert.deepEqual(glance({ column: "backlog" }), ["idle", "Draft", "draft"]);
  assert.deepEqual(glance({ column: "planning" }), ["idle", "Paused", ""]);
  assert.deepEqual(glance({ column: "review" }), ["idle", "In review", ""]);
  assert.deepEqual(glance({ column: "done" }), ["idle", "Done", ""]);
});

test("the pull request's tip names its number, its state and its checks", () => {
  assert.equal(pullTitle({ number: 7, state: "OPEN", checks: "failing" }), "#7 · open · checks failing");
  assert.equal(pullTitle({ number: 8, state: "MERGED" }), "#8 · merged");
});

test("the detail behind a card's state is what it last said, asked or failed with", () => {
  assert.equal(said(card({ state: "waiting", items: [{ kind: "ask", ask: "permission", tool: "Bash", status: "pending" }] })), "Asks to use Bash");
  assert.equal(said(card({ state: "failed", items: [{ kind: "error", text: "boom\nstack" }] })), "boom");
  assert.equal(said(card({ state: "running" })), "Starting…");
  assert.equal(said(card({ items: [{ kind: "result", text: "Done.\nmore" }] })), "Done.");
});

test("the clip counts the pictures given with the task and with every message of the person", () => {
  assert.equal(pictures(card()), 0);
  const items = [{ kind: "user", images: ["a.png", "b.png"] }, { kind: "text", images: ["x.png"] }, { kind: "user" }];
  assert.equal(pictures(card({ images: ["first.png"], items })), 3);
});

test("a person keeps one tint wherever their tasks are, and different people may differ", () => {
  assert.equal(hueOf("ana"), hueOf("ana"));
  assert.ok(Number.isInteger(hueOf("")));
  assert.ok(new Set(["ana", "bruno", "carla", "davi", "eva", "fabio"].map(hueOf)).size > 1);
});

test("each column counts all its cards, shows at most twenty done ones, and puts what needs a person first", () => {
  const done = Array.from({ length: 25 }, (_, at) => card({ id: `d${at}`, column: "done" }));
  const working = [card({ id: "f", state: "failed" }), card({ id: "i" }), card({ id: "r", state: "running" }), card({ id: "w", state: "waiting" })];
  const columns = columnsOf([...done, ...working, card({ id: "b", column: "backlog" })]);
  assert.deepEqual(columns.map((each) => each.count), [1, 0, 4, 0, 25]);
  assert.equal(columns[4].cards.length, 20);
  assert.deepEqual(columns[2].cards.map((each) => each.id), ["w", "r", "i", "f"]);
  assert.deepEqual(columns[4].cards.slice(0, 2).map((each) => each.id), ["d0", "d1"]);
});

test("a card is dropped only into another known column, by someone who may drive", () => {
  const may = { drive: true };
  assert.equal(droppable(card(), "review", may), true);
  assert.equal(droppable(card(), "working", may), false);
  assert.equal(droppable(card(), "elsewhere", may), false);
  assert.equal(droppable(undefined, "review", may), false);
  assert.equal(droppable(card(), "review", { drive: false }), false);
});

test("the agent is an assignee of its own, told apart by its id", () => {
  assert.equal(isAgent({ id: AGENT, name: "Beta" }), true);
  assert.equal(isAgent({ id: "ana", name: "Agent" }), false);
  assert.equal(isAgent(null), false);
  assert.deepEqual(shownPerson(card({ assignee: { id: AGENT, name: "Beta" } })), { person: { id: AGENT, name: "Beta" }, assigned: true });
});

test("the team offered is the current squad's members, everyone when it has none, and always whoever holds the task", () => {
  const people = [
    { id: "ana", name: "Ana" },
    { id: "bia", name: "Bia" },
    { id: "cid", name: "Cid" },
    { id: AGENT, name: "Someone" },
    { id: "", name: "Nameless" },
  ];
  const projects = [
    { id: "pay", name: "Payments", members: ["bia", "cid"] },
    { id: "empty", name: "Empty", members: [] },
  ];
  const ids = (now, squad) => teamOf(now, { people, projects, squad }).map((each) => each.id || each.name);
  assert.deepEqual(ids(null, "pay"), ["bia", "cid"]);
  assert.deepEqual(ids(null, "empty"), ["ana", "bia", "cid"]);
  assert.deepEqual(ids(null, ""), ["ana", "bia", "cid"]);
  assert.deepEqual(ids({ id: "ana", name: "Ana" }, "pay"), ["bia", "cid", "ana"]);
  assert.deepEqual(ids({ id: "", name: "Marina" }, "pay"), ["bia", "cid", "Marina"]);
  assert.deepEqual(ids({ id: AGENT, name: "Beta" }, "pay"), ["bia", "cid"]);
  assert.deepEqual(teamOf(null), []);
});

test("a card's avatar is its assignee, its owner when nobody is assigned, and nobody when it has neither", () => {
  const ana = { id: "1", name: "Ana Souza" };
  const bruno = { id: "2", name: "Bruno" };
  assert.deepEqual(shownPerson(card({ assignee: ana, owner: bruno })), { person: ana, assigned: true });
  assert.deepEqual(shownPerson(card({ assignee: null, owner: bruno })), { person: bruno, assigned: false });
  assert.deepEqual(shownPerson(card({ assignee: { id: "", name: "Someone from the tracker" } })), { person: { id: "", name: "Someone from the tracker" }, assigned: true });
  assert.deepEqual(shownPerson(card()), { person: null, assigned: false });
});

test("the priorities are the five the server takes, in order, and anything else reads as none", () => {
  assert.deepEqual(PRIORITIES.map((each) => [each.id, each.label()]), [
    ["none", "No priority"],
    ["urgent", "Urgent"],
    ["high", "High"],
    ["medium", "Medium"],
    ["low", "Low"],
  ]);
  assert.equal(priorityOf(card({ priority: "high" })), "high");
  assert.equal(priorityOf(card({ priority: "blocker" })), "none");
  assert.equal(priorityOf(card()), "none");
  assert.equal(priorityName("urgent"), "Urgent");
  assert.equal(priorityName("odd"), "No priority");
});

test("the priority glyph is three dashes for none, a filled mark for urgent and as many lit bars as the level", () => {
  const lit = (level) => priorityMarkup(level).match(/<rect [^>]*>/g).filter((each) => !each.includes("opacity")).length;
  assert.equal(priorityMarkup("none").match(/<rect /g).length, 3);
  assert.ok(!priorityMarkup("none").includes("opacity"));
  assert.match(priorityMarkup("urgent"), /fill-rule="evenodd"/);
  assert.equal(lit("high"), 3);
  assert.equal(lit("medium"), 2);
  assert.equal(lit("low"), 1);
});
