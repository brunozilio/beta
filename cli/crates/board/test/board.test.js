import assert from "node:assert/strict";
import { test } from "node:test";
import { fullOf, lined, placeSaid } from "../page/lanes.js";
import { AGENT, PRIORITIES, STAGES, columnsOf, droppable, hueOf, isAgent, pictures, priorityMarkup, priorityName, priorityOf, priorityTip, pullTitle, said, shownPerson, teamOf, viewOf } from "../page/cardview.js";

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
});

const operator = { approve: true, drive: true };
const ana = { me: "ana", may: operator };
const bia = { me: "bia", may: operator };
const reason = (more, who = ana) => {
  const view = viewOf(card({ owner: { id: "ana" }, ...more }), who);
  return [view.kind, view.lead, view.why, view.glyph, view.needs];
};
const asked = (more) => ({ state: "waiting", items: [{ kind: "ask", status: "pending", ...more }] });

test("a card that waits on the viewer says what to do about it, with the whole reason behind it", () => {
  assert.deepEqual(reason(asked({ ask: "permission", tool: "Bash", input: { command: "npm test\n  -- refunds" } })), ["need", "Run npm test -- refunds", "Run npm test -- refunds", "wait", true]);
  assert.deepEqual(reason(asked({ ask: "permission", tool: "Edit", input: { file_path: "/w/src/refund.ts" } })), ["need", "Edit refund.ts", "Edit /w/src/refund.ts", "wait", true]);
  assert.deepEqual(reason(asked({ ask: "permission", tool: "Write", input: { file_path: "/w/a.ts" } })), ["need", "Create a.ts", "Create /w/a.ts", "wait", true]);
  assert.deepEqual(reason(asked({ ask: "permission", tool: "WebFetch", input: { url: "https://x.example" } })), ["need", "Allow WebFetch", "Allow WebFetch", "wait", true]);
  assert.deepEqual(reason(asked({ ask: "permission", tool: "Bash" })), ["need", "Allow Bash", "Allow Bash", "wait", true]);
  assert.deepEqual(reason(asked({ ask: "question", questions: [{ text: "Which currency?" }] })), ["need", "Answer a question", "Answer a question: Which currency?", "ask", true]);
  assert.deepEqual(reason(asked({ kind: "dialog", dialog: { title: "Pick a login" } })), ["need", "Pick a login", "Pick a login", "wait", true]);
  assert.deepEqual(reason(asked({ kind: "dialog" })), ["need", "Needs your answer", "Needs your answer", "wait", true]);
  assert.deepEqual(reason({ state: "waiting", planState: "pending" }), ["need", "Approve the plan", "Approve the plan", "wait", true]);
  assert.deepEqual(glance({ state: "running" }), ["work", "Working", "work"]);
});

test("a reason is one line and never longer than four hundred characters", () => {
  const [, lead] = reason(asked({ ask: "permission", tool: "Bash", input: { command: "x".repeat(5000) } }));
  assert.equal(lead.length, "Run ".length + 400);
  assert.ok(lead.endsWith("…"));
});

test("a failed card says its error to whoever holds it and only that it failed to everyone else", () => {
  const broken = { state: "failed", items: [{ kind: "error", text: "timed out\nafter 3 attempts" }] };
  assert.deepEqual(reason(broken), ["fail", "timed out after 3 attempts", "Failed: timed out after 3 attempts", "fail", true]);
  assert.deepEqual(reason({ state: "failed" }), ["fail", "Stopped", "Stopped", "stop", true]);
  assert.deepEqual(reason(broken, bia), ["fail", "Failed", "", "fail", false]);
  assert.deepEqual(reason(broken, { me: "ana", may: { approve: true, drive: false } }), ["fail", "Failed", "", "fail", false]);
  assert.deepEqual(reason({ ...broken, assignee: { id: "bia", name: "Bia" } }, bia).at(-1), true);
});

test("a card waiting on someone else says it asked or has a plan ready, with its time", () => {
  const question = { state: "waiting", owner: { id: "ana" }, items: [{ kind: "ask", ask: "question", status: "pending" }] };
  const seen = (more, who) => {
    const view = viewOf(card({ ...question, ...more }), who);
    return [view.kind, view.lead, view.glyph, view.needs, view.dated];
  };
  assert.deepEqual(seen({}, ana), ["need", "Answer a question", "ask", true, false]);
  assert.deepEqual(seen({}, bia), ["idle", "Asked", "ask", false, true]);
  assert.deepEqual(seen({ assignee: { id: "bia", name: "Bia" } }, bia), ["need", "Answer a question", "ask", true, false]);
  assert.deepEqual(seen({ items: [] }, bia), ["idle", "Plan ready", "", false, true]);
  assert.deepEqual(seen({ items: [{ kind: "ask", ask: "permission", status: "pending" }] }, bia), ["idle", "Asked", "wait", false, true]);
  assert.equal(viewOf(card({ state: "running" })).dated, true);
});

test("a pull request ready for review needs whoever drives the task, and is in review for everyone else", () => {
  const review = { column: "review", pull: { number: 7, state: "OPEN", checks: "passing", additions: 17, deletions: 4 } };
  assert.deepEqual(reason(review), ["need", "Review +17 −4", "Review +17 −4 · #7", "wait", true]);
  assert.deepEqual(reason({ ...review, pull: { number: 7, state: "OPEN", checks: "passing" } }), ["need", "Review the changes", "Review the changes · #7", "wait", true]);
  assert.deepEqual(reason(review, bia), ["idle", "In review", "", "pull", false]);
  assert.deepEqual(reason({ ...review, pull: { number: 7, state: "OPEN", checks: "failing" } }), ["fail", "Checks failing", "Checks failing", "fail", true]);
  assert.deepEqual(reason({ ...review, pull: { number: 7, state: "OPEN", checks: "failing" } }, bia), ["fail", "Checks failing", "", "pull", false]);
  const clash = { ...review, base: "origin/main", pull: { number: 7, state: "OPEN", mergeable: "CONFLICTING" }, items: [{ id: "k", kind: "pull", event: "conflict", base: "main" }] };
  assert.deepEqual(reason(clash), ["fail", "Conflict with main", "Conflict with main", "fail", true]);
  assert.deepEqual(reason({ ...clash, state: "running" }).slice(0, 2), ["work", "Working"]);
  assert.deepEqual(reason({ ...review, items: [{ id: "o", kind: "pull", event: "opened", by: { id: "ana" } }] }).slice(0, 2), ["need", "Merge #7"]);
});

test("a card that asks to run a command leaves out the way to its own folder", () => {
  const command = "cd /w/task/api && npm test";
  const waits = { state: "waiting", worktree: "/w/task", items: [{ id: "a", kind: "ask", ask: "permission", status: "pending", tool: "Bash", input: { command } }] };
  assert.deepEqual(reason(waits).slice(1, 3), ["Run npm test", `Run ${command}`]);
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
  assert.deepEqual(columns[2].cards.map((each) => each.id), ["w", "f", "i", "r"]);
  assert.deepEqual(columns[4].cards.slice(0, 2).map((each) => each.id), ["d0", "d1"]);
});

test("a column puts the viewer's failed cards with the ones that wait on them and counts both", () => {
  const cards = [
    card({ id: "run", state: "running" }),
    card({ id: "theirs", state: "failed", owner: { id: "bia" } }),
    card({ id: "mine", state: "failed", owner: { id: "ana" } }),
    card({ id: "plan", state: "waiting", owner: { id: "ana" } }),
  ];
  const build = (who) => columnsOf(cards, who)[2];
  assert.deepEqual(build(ana).cards.map((each) => each.id), ["mine", "plan", "run", "theirs"]);
  assert.deepEqual([build(ana).count, build(ana).needs], [4, 2]);
  assert.deepEqual([build(bia).count, build(bia).needs], [4, 1]);
});

test("a card keeps its place while its activity, state and arrival order change, until it changes column", () => {
  const entered = (id, at, more = {}) => card({ id, column: "working", stays: [{ column: "working", at }], ...more });
  const places = (cards, column = 2) => columnsOf(cards, ana)[column].cards.map((each) => each.id);
  const one = entered("one", 1, { updatedAt: 1 });
  const two = entered("two", 2, { updatedAt: 2 });
  const three = entered("three", 3, { updatedAt: 3 });
  assert.deepEqual(places([one, two, three]), ["three", "two", "one"]);
  const busy = [{ ...one, state: "running", updatedAt: 90 }, { ...three, state: "failed", owner: { id: "bia" } }, { ...two, updatedAt: 50 }];
  assert.deepEqual(places(busy), ["three", "two", "one"]);
  assert.deepEqual(places([{ ...one, state: "waiting", owner: { id: "ana" } }, two, three]), ["one", "three", "two"]);
  assert.deepEqual(places([two, three, one]), ["three", "two", "one"]);
  const back = { ...one, column: "review", stays: [...one.stays, { column: "review", at: 4 }] };
  assert.deepEqual(places([entered("old", 3, { column: "review", stays: [{ column: "review", at: 3 }] }), back], 3), ["one", "old"]);
});

test("cards with no record of entering the column stand by creation, then by id", () => {
  const cards = [card({ id: "b", createdAt: 5 }), card({ id: "c", createdAt: 9 }), card({ id: "a", createdAt: 5 }), card({ id: "d", createdAt: 1, stays: [{ column: "backlog", at: 7 }] })];
  const placed = (given) => columnsOf(given.map((each) => ({ ...each, column: "working" })), ana)[2].cards.map((each) => each.id);
  assert.deepEqual(placed(cards), ["c", "a", "b", "d"]);
  assert.deepEqual(placed([...cards].reverse()), ["c", "a", "b", "d"]);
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
  assert.equal(priorityTip(card({ priority: "high", priorityBy: "agent" })), "Suggested priority");
  assert.equal(priorityTip(card({ priority: "high", priorityBy: "hand" })), "Priority");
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

test("a task in the queue says its place and stands last in its column, in the order it starts", () => {
  const line = (id, place, more = {}) => card({ id, lane: { name: "working", place }, ...more });
  const cards = [line("second", 2), card({ id: "broken", state: "failed" }), line("first", 1), card({ id: "runs", state: "running" })];
  const build = columnsOf(cards, ana).find((each) => each.spec.id === "working");
  assert.deepEqual(build.cards.map((each) => each.id).slice(-2), ["first", "second"]);
  const { free, line: waiting } = lined(build.cards);
  assert.deepEqual([free.length, waiting.map((each) => each.id)], [2, ["first", "second"]]);
  assert.deepEqual(glance({ lane: { place: 2 } }), ["line", "In the queue, #2", ""]);
  assert.equal(placeSaid({ lane: {} }), "In the queue");
  assert.deepEqual(lined([card()]).line, []);
});

test("a column says how many work of how many may only while it has a limit", () => {
  const lanes = { planning: { limit: null, busy: 1 }, working: { limit: 4, busy: 4 } };
  assert.deepEqual(["planning", "working", "review"].map((column) => fullOf(lanes, column)), ["", "4 of 4", ""]);
  assert.equal(fullOf(undefined, "working"), "");
});
