import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
const { createReading } = await import("../page/reading.js");
const { awaitedView } = await import("../page/reviewmap.js");
const { foldersOf, LISTED, reviewSteps, splitUp } = await import("../page/reviewsteps.js");
const { createStages, navOf, stirred } = await import("../page/stagenav.js");
const { stepRow } = await import("../page/stepper.js");

const DIFF = (paths) => paths.map((path) => `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1 +1 @@\n-a\n+b\n`).join("");
const PATHS = ["src/create.ts", "src/errors.ts", "test/create.ts"];
const MAP = { start: 1, clusters: [{ name: "Amount", files: PATHS.slice(0, 2) }, { name: "Tests", files: PATHS.slice(2) }] };
const card = (more = {}) => ({ id: "c", column: "review", state: "idle", items: [], pull: { number: 7, state: "OPEN" }, plan: "", planState: "none", worktree: "/w", ...more });
const docOf = (more = {}) => ({ diff: DIFF(PATHS), map: MAP, diffError: "", stage: -1, picked: null, ...more });

function store() {
  const kept = {};
  return { kept, getItem: (key) => kept[key] ?? null, setItem: (key, value) => (kept[key] = value), removeItem: (key) => delete kept[key] };
}

function readOf(doc, held = card(), storage = store()) {
  const reading = createReading("c", doc, storage);
  reading.refresh(held);
  return reading;
}

const stageOf = (stages, id) => stages.find((stage) => stage.id === id);

test("the clusters are the steps of Review in both views, ticked once viewed, and only the review marks the one on screen", () => {
  const doc = docOf();
  const reading = readOf(doc);
  assert.equal(reading.picked, 1);
  reading.mark(PATHS.slice(0, 2), true);
  const seen = (look) => {
    const stages = navOf({ card: card(), doc, look, reading });
    return [stages.filter((stage) => stage.shown).map((stage) => stage.id), stageOf(stages, "review").steps.map((step) => [step.name, step.state, step.on])];
  };
  assert.deepEqual(seen("review"), [["review"], [["Amount", "done", false], ["Tests", "todo", true]]]);
  assert.deepEqual(seen("activity"), [["shipped"], [["Amount", "done", false], ["Tests", "todo", false]]]);
});

test("a stage away from the screen tells how far it is, and one with nothing to review says nothing and leads nowhere", () => {
  const doc = docOf({ stage: 0 });
  const away = navOf({ card: card(), doc, look: "activity", reading: readOf(doc) });
  assert.equal(stageOf(away, "brief").shown, true);
  assert.equal(stageOf(away, "review").side, "0/2");
  const empty = docOf({ diff: "", map: null });
  const building = card({ column: "working", pull: null });
  const review = stageOf(navOf({ card: building, doc: empty, look: "activity", reading: readOf(empty, building) }), "review");
  assert.deepEqual([review.side, review.off], ["", true]);
  assert.equal(stageOf(navOf({ card: card(), doc: empty, look: "activity", reading: readOf(empty) }), "review").off, false);
});

test("without a map the steps are the files, each told apart from one of the same name", () => {
  const { files, viewed } = readOf(docOf({ map: null }));
  const steps = reviewSteps({ files, clusters: [], picked: -1, current: PATHS[1], viewed });
  assert.deepEqual(steps.map((step) => [step.name, step.title, step.on]), [["src/create.ts", PATHS[0], false], ["errors.ts", PATHS[1], true], ["test/create.ts", PATHS[2], false]]);
  assert.deepEqual(steps[1].at, { path: PATHS[1] });
});

test("too many files are told by their folders, each leading to its first file not viewed yet", () => {
  const paths = Array.from({ length: LISTED + 2 }, (_, at) => `app/${at % 2 ? "web/page" : "api/page"}/f${at}.ts`);
  const reading = readOf(docOf({ map: null, diff: DIFF(paths) }));
  reading.mark([paths[0]], true);
  const steps = reviewSteps({ ...reading, current: paths[1] });
  assert.deepEqual(steps.map((step) => [step.name, step.side, step.at.path, step.on]), [["api/page", "1/7", paths[2], false], ["web/page", "0/7", paths[1], true]]);
  const deep = Array.from({ length: LISTED + 8 }, (_, at) => ({ path: `lib/${at % 4}/${at}/f.ts` }));
  assert.deepEqual(foldersOf(deep).map((each) => each.dir), ["lib/0", "lib/1", "lib/2", "lib/3"]);
  const flat = readOf(docOf({ map: null, diff: DIFF(Array.from({ length: LISTED + 1 }, (_, at) => `f${at}.ts`)) }));
  assert.equal(reviewSteps(flat).length, LISTED + 1);
});

test("what was viewed is kept until the file changes, and the cluster on screen stays when the changes are read again", () => {
  const storage = store();
  const doc = docOf();
  const reading = readOf(doc, card(), storage);
  reading.mark(PATHS, true);
  assert.deepEqual(reading.counted(), { done: 2, all: 2, clustered: true, here: true });
  reading.pick(0);
  const before = reading.version;
  reading.refresh(card());
  assert.equal(reading.version, before);
  doc.diff = doc.diff.replace("+b\n", "+c\n");
  reading.refresh(card());
  assert.deepEqual([reading.version, reading.picked, reading.viewed(PATHS[0]), reading.viewed(PATHS[1])], [before + 1, 0, false, true]);
  assert.equal(readOf(doc, card(), storage).viewed(PATHS[1]), true);
});

test("the column is drawn again only when it changed, keeps the focus, and hands over what was clicked", () => {
  globalThis.localStorage = store();
  const doc = docOf();
  const reading = createReading("c", doc);
  const went = [];
  const stages = createStages({ read: () => ({ card: card(), doc, look: "review" }), reading, onStage: (id) => went.push(id), onStep: (at) => went.push(at) });
  stages.paint();
  const buttons = () => stages.element.querySelectorAll("[data-focus]");
  const named = (key) => buttons().find((each) => each.getAttribute("data-focus") === key);
  const first = named("cluster:0");
  stages.paint();
  assert.equal(named("cluster:0"), first);
  first.focus();
  first.click();
  named("stage:build").click();
  assert.deepEqual(went, [{ cluster: 0 }, "build"]);
  reading.pick(0);
  stages.paint();
  assert.notEqual(named("cluster:0"), first);
  assert.equal(document.activeElement, named("cluster:0"));
  assert.equal(document.activeElement.getAttribute("aria-current"), "step");
  assert.equal(stages.side.count(), "0/2");
});

test("a segment fills only when its stage or step was just done, and a branch is drawn only when its stage opens", () => {
  const step = (name, state) => ({ key: `step:${name}`, name, state });
  const stage = (id, when, shown, steps = []) => ({ id, when, shown, steps });
  const before = [stage("build", "now", true, [step("a", "done"), step("b", "work"), step("c", "todo")]), stage("review", "next", false, [step("d", "todo")])];
  const told = (was, now) => stirred(was, now).map((each) => [Boolean(each.fill), Boolean(each.grow), each.steps.map((one) => Boolean(one.fill))]);
  const still = [[false, false, [false, false, false]], [false, false, [false]]];
  assert.deepEqual(told([], before), still);
  assert.deepEqual(told(before, before), still);
  assert.deepEqual(told(before, [stage("build", "now", true, [step("a", "done"), step("b", "done"), step("other", "done")]), before[1]])[0], [false, false, [false, true, false]]);
  assert.deepEqual(told(before, [{ ...before[0], when: "past", shown: false }, stage("review", "now", true, [step("d", "done")])]), [[true, false, [false, false, false]], [false, true, [false]]]);
});

test("a step done while its stage is open is marked once, and a plain repaint marks nothing", () => {
  globalThis.localStorage = store();
  const doc = docOf();
  const reading = createReading("c", doc);
  const stages = createStages({ read: () => ({ card: card(), doc, look: "review" }), reading, onStage: () => {}, onStep: () => {} });
  const marked = () => stages.element.querySelectorAll(".fill").length + stages.element.querySelectorAll(".grow").length;
  stages.paint();
  assert.equal(marked(), 0);
  reading.mark(PATHS.slice(0, 2), true);
  stages.paint();
  assert.equal(stages.element.querySelectorAll(".fill").length, 1);
  assert.equal(stages.element.querySelectorAll(".done").length, 2);
  reading.pick(0);
  stages.paint();
  assert.equal(marked(), 0);
});

test("a stage shows its model beside its count, the same node in every repaint, and the modes stay at the foot", () => {
  globalThis.localStorage = store();
  const doc = docOf();
  const reading = createReading("c", doc);
  const node = document.createElement("button");
  const modes = { element: document.createElement("div"), paint: () => {} };
  const models = { of: (stage) => (stage === "review" ? node : null), key: () => "" };
  const stages = createStages({ read: () => ({ card: card(), doc, look: "activity" }), reading, onStage: () => {}, onStep: () => {}, models, modes });
  stages.paint();
  assert.equal(node.parentNode.querySelector(".stage-side").textContent, "0/2");
  node.focus();
  reading.mark(PATHS.slice(0, 2), true);
  stages.paint();
  assert.equal(node.parentNode.querySelector(".stage-side").textContent, "1/2");
  assert.equal(document.activeElement, node);
  assert.equal(stages.element.children.at(-1).children[0], modes.element);
});

test("a reading that failed is tried again from its step, with the review model as it is now, by whoever drives and while the agent rests", () => {
  globalThis.localStorage = store();
  const failed = (more = {}) => card({ gate: { print: "p" }, opinion: { id: "o", state: "failed", model: "kiro:glm-5", by: { id: "server" }, error: "Too many requests" }, tiers: { review: { model: "kiro:glm-5" } }, ...more });
  const drawn = (held, { drive = true, doc = docOf(), look = "review" } = {}) => {
    const asked = [];
    const stages = createStages({ read: () => ({ card: held, doc, look, drive }), reading: createReading("c", doc), onStage: () => {}, onStep: () => {}, onAgain: (model) => asked.push(model) });
    stages.paint();
    const again = () => stages.element.querySelector(".step-again");
    return { stages, again, press: () => (again().click(), asked) };
  };
  const held = failed();
  const { stages, again, press } = drawn(held);
  assert.deepEqual([again().textContent, again().getAttribute("data-tip")], ["Try again", "glm-5"]);
  assert.deepEqual(press(), ["kiro:glm-5"]);
  held.tiers = { review: { model: "openai:gpt-5" } };
  stages.paint();
  assert.equal(again().getAttribute("data-tip"), "gpt-5");
  assert.deepEqual(press(), ["kiro:glm-5", "openai:gpt-5"]);
  assert.deepEqual(drawn(failed(), { doc: docOf({ diff: null, map: null, stage: 3 }), look: "activity" }).press(), ["kiro:glm-5"]);
  assert.equal(drawn(failed(), { drive: false }).again(), null);
  assert.equal(drawn(failed({ tiers: { review: { model: "off" } } }), { doc: docOf({ readers: ["openai:gpt-5"] }) }).again(), null);
  assert.equal(drawn(failed({ tiers: { review: { model: "kiro:auto" } } }), { doc: docOf({ readers: ["openai:gpt-5"] }) }).again(), null);
  const opening = docOf({ diff: null, map: null, readers: [] });
  const unread = drawn(failed({ tiers: { review: { model: "off" } } }), { doc: opening });
  assert.equal(unread.again(), null);
  Object.assign(opening, { diff: DIFF(PATHS), map: MAP, readers: ["kiro:glm-5"] });
  unread.stages.paint();
  assert.deepEqual(unread.press(), ["kiro:glm-5"]);
  for (const state of ["running", "done"]) assert.equal(drawn(failed({ opinion: { ...held.opinion, state } })).again(), null);
  const busy = drawn(failed({ state: "running" }));
  assert.deepEqual([busy.press(), busy.again().getAttribute("data-tip")], [[], "Wait for the agent to finish"]);
  assert.deepEqual(drawn(failed(), { doc: docOf({ asked: true }) }).press(), []);
});

test("a step's state is said in words to who cannot see its mark", () => {
  const said = (state) => stepRow({ name: "Read", state }).querySelector(".step-i").getAttribute("aria-label");
  assert.deepEqual([said("work"), said("done"), said("todo"), said("listed")], ["Working", "Done", null, null]);
});

test("the top bar gives the whole figures only while the page shows one part of the changes at a time", () => {
  assert.equal(splitUp({ clusters: [] }), false);
  assert.equal(splitUp({ clusters: [{}] }), false);
  assert.equal(splitUp({ clusters: [{}, {}] }), true);
});

test("while the changes load the groups are already the steps of Review, count nothing and keep the one picked", () => {
  const doc = docOf({ diff: null, map: null, early: MAP });
  const reading = readOf(doc);
  assert.deepEqual([reading.waiting, reading.files.length, reading.picked], [true, 0, 1]);
  assert.deepEqual(reading.counted(), { done: 0, all: 0, clustered: false, here: false });
  const steps = () => stageOf(navOf({ card: card(), doc, look: "review", reading }), "review").steps.map((step) => [step.name, step.on]);
  assert.deepEqual(steps(), [["Amount", false], ["Tests", true]]);
  reading.pick(0);
  Object.assign(doc, { diff: DIFF([...PATHS, "new.ts"]), map: { ...MAP, clusters: [...MAP.clusters, { other: true, name: "", files: ["new.ts"] }] } });
  reading.refresh(card());
  assert.equal(reading.waiting, false);
  assert.deepEqual(steps(), [["Amount", true], ["Tests", false], ["Other changes", false]]);
});

test("changes that could not be read, or that came empty, show no group kept from before", () => {
  for (const more of [{ diff: null, diffError: "offline" }, { diff: "" }]) {
    const reading = readOf(docOf({ map: null, early: MAP, ...more }));
    assert.deepEqual([reading.waiting, reading.clusters.length], [false, 0]);
  }
});

test("a group whose code is loading names its files and opens the first one not viewed", () => {
  const files = PATHS.slice(0, 2).map((path) => ({ path }));
  const view = awaitedView(files, (path) => path === PATHS[0]);
  assert.deepEqual(view.querySelectorAll(".rv-path").map((path) => path.textContent), PATHS.slice(0, 2));
  assert.deepEqual(view.querySelectorAll(".rv-file").map((file) => file.className.includes("open")), [false, true]);
  assert.equal(view.getAttribute("aria-busy"), "true");
});
