import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { lasted, paidOf, summaryCard, summaryRows, testsSaid, tokens, workedOf } from "../page/summary.js";
import { planEditor } from "../page/planedit.js";
import { outlineOf, planBody, planName } from "../page/planview.js";
import { learn } from "../page/words.js";
import { taskStep } from "../page/nextstep.js";
import { pullRow, ready, readyRow } from "../page/prrows.js";
import { bounded, briefDoc, briefOf, same, wholeBrief } from "../page/brief.js";

fakeDom();

const card = (more = {}) => ({ id: "c", column: "working", state: "idle", items: [], pull: null, ...more });

test("the time worked reads in seconds, minutes, or hours and minutes", () => {
  assert.equal(lasted(42_000), "42 s");
  assert.equal(lasted(12 * 60_000), "12 min");
  assert.equal(lasted(108 * 60_000), "1h 48m");
  assert.equal(lasted(125 * 60_000), "2h 05m");
  assert.equal(lasted(undefined), "0 s");
});

test("token counts shorten to thousands and millions", () => {
  assert.equal(tokens(512), "512");
  assert.equal(tokens(96_400), "96k");
  assert.equal(tokens(1_234_000), "1.2M");
  assert.equal(tokens(999_700), "1.0M");
});

test("the summary shows the last test run, the time and the tokens, and the cost apart", () => {
  const spent = { input: 412_000, output: 18_000, cost: 3.18 };
  const rows = summaryRows(card({ spent, clock: { worked: 14 * 60_000 }, tests: { passed: 41, failed: 0, command: "cargo test" } }));
  assert.deepEqual(
    rows.map((row) => [row.label, row.value, row.tone || ""]),
    [
      ["Tests", "41 passed", "ok"],
      ["Time", "14 min", ""],
      ["Tokens", "430k", ""],
    ],
  );
  assert.equal(rows[2].tip, "412k in, 18k out");
  const failing = summaryRows(card({ tests: { passed: 39, failed: 2 } }));
  assert.deepEqual([failing[0].value, failing[0].tone], ["2 failed", "bad"]);
});

test("a task that spent nothing and ran no tests has no summary", () => {
  assert.equal(summaryCard(card()), null);
  assert.notEqual(summaryCard(card({ spent: { cost: 0.84, input: 90_000, output: 6000 } })), null);
});

test("a plan named only Plan gives no name, so its row does not say it twice", () => {
  assert.equal(planName({ plan: "# Plan\n\n1. One" }), "");
  assert.equal(planName({ plan: "# Implementation plan:\n\n1. One" }), "");
  assert.equal(planName({ plan: "# Pix refund flow\n\n1. One" }), "Pix refund flow");
  assert.equal(planName({ plan: "# Plan", outline: { title: "Webhooks v2", steps: ["a"] } }), "Webhooks v2");
  assert.equal(planName({ plan: "no heading" }), "");
});

test("a plan's outline is used only when it has steps, and lists its goal and steps", () => {
  assert.equal(outlineOf({ outline: null }), null);
  assert.equal(outlineOf({ outline: { steps: ["", 3] } }), null);
  const outline = outlineOf({ outline: { goal: "Refund in full.", steps: ["Endpoint", "Ledger"], files: ["src/a.rs", 7] } });
  assert.deepEqual(outline.steps.map((step) => step.text), ["Endpoint", "Ledger"]);
  assert.equal(planBody({ plan: "# Plan\n\nprose" }), null);
  const body = planBody({ outline: { goal: "Refund in full.", steps: ["Endpoint", "Ledger"], files: ["src/a.rs"] } });
  assert.equal(body.querySelector(".pv-steps").children.length, 2);
  assert.doesNotMatch(body.textContent, /src/);
});

const PLAN = {
  id: "p1",
  kind: "plan",
  outline: {
    goal: "",
    before: [{ title: "Antes de executar", text: "Sem **acesso** ao banco." }, { title: "", text: "Falta decidir." }, 7],
    heading: "O que muda",
    steps: ["Endpoint", "", "Ledger"],
    details: ["", "", "one line each"],
    files: ["shop/src/api/a.rs"],
    after: [{ title: "", text: "Atras de uma flag." }, { title: "Como testar", text: "- make check" }, { title: "Fora do escopo", text: "" }],
  },
};

test("what the agent wrote around the steps is all there: before them open, after them under headings that open", () => {
  const body = planBody(PLAN);
  const parts = body.querySelectorAll(".pv-part");
  assert.deepEqual(parts.map((part) => part.textContent), ["Antes de executarSem acesso ao banco.", "Falta decidir.", "Atras de uma flag.", "Fora do escopo"]);
  assert.deepEqual(body.querySelectorAll(".pv-title").map((title) => title.textContent), ["Antes de executar", "O que muda", "Fora do escopo"]);
  const folds = body.querySelectorAll(".pv-fold");
  assert.deepEqual(folds.map((fold) => fold.textContent), ["Como testar"]);
  assert.doesNotMatch(body.textContent, /a\.rs/);
  const shut = body.querySelector(".pv-shut");
  const text = shut.children[1];
  assert.equal(text.hidden, true);
  assert.equal(folds[0].getAttribute("aria-expanded"), "false");
  folds[0].click();
  assert.equal(text.hidden, false);
  assert.equal(folds[0].getAttribute("aria-expanded"), "true");
  assert.equal(planBody(PLAN).querySelector(".pv-shut").children[1].hidden, false);
});

test("the heading the program asks for is shown in the person's language", async () => {
  const speaking = (language, words) => {
    globalThis.localStorage = { getItem: () => language };
    globalThis.document.documentElement = {};
    globalThis.fetch = async () => ({ ok: true, json: async () => ({ language, words }) });
    return learn();
  };
  await speaking("pt", { Steps: "Passos" });
  const outline = { ...PLAN.outline, heading: "Steps", after: [{ title: "Steps", text: "mais" }, { title: "Testes", text: "a" }] };
  const body = planBody({ ...PLAN, id: "p2", outline });
  assert.equal(body.querySelectorAll(".pv-title")[1].textContent, "Passos");
  assert.deepEqual(body.querySelectorAll(".pv-fold").map((fold) => fold.textContent), ["Passos", "Testes"]);
  await speaking("en", {});
});

test("what is written under a step opens from that step alone, in the plan being edited too", () => {
  for (const view of [planBody(PLAN), planEditor(PLAN, {})]) {
    const more = view.querySelectorAll(".pv-more");
    assert.equal(more.length, 1);
    assert.equal(view.querySelector(".pv-detail").textContent, "one line each");
    assert.match(view.textContent, /Sem acesso ao banco/);
    assert.match(view.textContent, /make check/);
  }
});

test("each event of a pull request is a row, and an unknown one is none", () => {
  const opened = pullRow({ kind: "pull", event: "opened", number: 482, added: 412, removed: 96 });
  assert.match(opened.textContent, /Opened#482\+412−96/);
  const approved = pullRow({ kind: "pull", event: "approved", by: { name: "marina" } }, { people: () => [] });
  assert.match(approved.textContent, /Approved/);
  assert.equal(pullRow({ kind: "pull", event: "closed" }), null);
});

test("an open pull request says what comes next: reviewing, or merging once the person went past it", () => {
  const pull = { number: 482, state: "OPEN", additions: 412, deletions: 96, checks: "passing", checksPassed: 18, checksTotal: 18 };
  const opened = { id: "o", kind: "pull", event: "opened", number: 482 };
  const open = (more = {}) => card({ column: "review", pull, items: [opened], ...more });
  assert.equal(ready(open()), "review");
  assert.equal(ready(open({ items: [{ ...opened, by: { id: "ana", name: "Ana" } }] })), "merge");
  assert.equal(ready(open({ state: "waiting" })), "");
  assert.equal(ready(open({ column: "working" })), "");
  for (const more of [{ state: "running" }, { pull: { ...pull, state: "MERGED" } }, { pull: { ...pull, checks: "pending" } }, { pull: { ...pull, mergeable: "CONFLICTING" } }]) assert.equal(readyRow(open(more)), null);
  assert.equal(readyRow(open()).textContent, "Changes ready");
  const past = open({ items: [{ ...opened, by: { id: "ana", name: "Ana" } }] });
  assert.equal(readyRow(past).textContent, "Ready to merge");
  const ran = [];
  const runs = { review: () => ran.push("review"), merge: () => ran.push("merge") };
  for (const each of [open(), past]) readyRow(each, runs).querySelector(".pr-acts").children[0].click();
  assert.deepEqual(ran, ["review", "merge"]);
  assert.deepEqual([open(), past].map((each) => taskStep(each, { may: { drive: true } })), ["review", "merge"]);
});

test("a conflict and a failing check are rows that say when they were settled", () => {
  const conflict = { kind: "pull", event: "conflict", base: "main" };
  assert.match(pullRow(conflict).textContent, /Conflict with main$/);
  assert.match(pullRow({ ...conflict, settled: 5 }).textContent, /Conflict with mainResolved$/);
  assert.match(pullRow({ kind: "pull", event: "checksFailed", checks: [{ name: "unit" }, { name: "lint" }] }).textContent, /Checks failingunit, lint$/);
});

test("a brief sends its problem and criteria trimmed, whole and without empty rows", () => {
  const brief = { problem: "  Carts look blank ", criteria: [{ text: " Says empty ", done: true }, { text: "   ", done: false }, { text: "x".repeat(600), done: false }] };
  const sent = bounded(brief);
  assert.equal(sent.problem, "Carts look blank");
  assert.deepEqual(sent.criteria[0], { text: "Says empty", done: true });
  assert.equal(sent.criteria.length, 2);
  assert.equal(sent.criteria[1].text.length, 600);
  assert.ok(same(brief, { problem: "Carts look blank", criteria: [{ text: "Says empty", done: true }, { text: "x".repeat(600) }] }));
});

test("a brief is read from the card, and only whoever may drive gets fields to write in", () => {
  const written = card({ column: "backlog", project: "p", brief: { problem: "Carts look blank", criteria: [{ text: "Says empty", done: false }, { text: 7 }] } });
  assert.deepEqual(briefOf(written), { problem: "Carts look blank", criteria: [{ text: "Says empty", done: false }] });
  assert.deepEqual(briefOf(card()), { problem: "", criteria: [] });
  const shown = briefDoc(written);
  assert.equal(shown.querySelector(".bf-problem").getAttribute("contenteditable"), null);
  assert.equal(briefDoc(card({ column: "backlog" })), null);
  const driven = briefDoc(written, { drive: true, onSave: () => true });
  assert.equal(driven.querySelector(".bf-problem").getAttribute("contenteditable"), "plaintext-only");
  assert.equal(driven.querySelectorAll(".bf-text").length, 2);
});

test("a test run says how many failed, or else how many passed", () => {
  assert.deepEqual(testsSaid({ passed: 41, failed: 0 }), { text: "41 passed", tone: "ok" });
  assert.deepEqual(testsSaid({ passed: 39, failed: 2 }), { text: "2 failed", tone: "bad" });
});

test("what the person asked for is shown whole beside the brief written later", () => {
  const asked = `${"Keep the filters. ".repeat(400)}The last word`;
  const draft = wholeBrief(card({ column: "backlog", source: "local", description: asked }), { drive: true, onSave: () => true });
  assert.ok(draft.querySelector(".prose").innerHTML.includes("The last word"));
  assert.ok(draft.querySelector(".bf-problem"));
  const written = wholeBrief(card({ source: "local", description: asked, brief: { problem: "Carts look blank", criteria: [] } }));
  assert.ok(written.querySelector(".prose").innerHTML.includes("The last word"));
  assert.equal(written.querySelector(".bf-problem").textContent, "Carts look blank");
  assert.equal(wholeBrief(card({ source: "local", description: asked })), null);
});

test("the time of a turn that runs counts as it goes, and a cost under a cent is not shown", () => {
  const clock = { worked: 2 * 60_000, since: 1_000_000 };
  assert.equal(workedOf({ clock }, 1_000_000 + 7 * 60_000), 9 * 60_000);
  assert.equal(workedOf({ clock }, 0), 2 * 60_000);
  assert.equal(workedOf({ clock: { ...clock, lost: true } }, 9e9), 0);
  assert.equal(summaryCard(card({ spent: { cost: 0.0049 } })), null);
  assert.equal(paidOf(card({ spent: { cost: 0.0049 }, clock: { worked: 1 } })), 0);
  assert.equal(paidOf(card({ spent: { cost: 0.02 }, clock: { worked: 1 } })), 0.02);
});

test("the tokens and the cost wait until the task's own session is in them", () => {
  const spent = { input: 638, output: 22, cost: 0.4, sessions: [{ id: "title" }] };
  const clock = { worked: 60_000 };
  assert.deepEqual(summaryRows(card({ spent, clock, session: "own" })).map((row) => row.label), ["Time"]);
  assert.equal(summaryCard(card({ spent, session: "own" })), null);
  assert.equal(paidOf(card({ spent, clock, session: "own" })), 0);
  const whole = { ...spent, sessions: [{ id: "title" }, { id: "own", full: true }] };
  const measured = { ...whole, sessions: [{ id: "own" }] };
  assert.deepEqual(summaryRows(card({ spent: measured, clock, session: "own" })).map((row) => row.label), ["Time"]);
  assert.equal(paidOf(card({ spent: { ...whole, cost: null }, clock, session: "own" })), 0);
  assert.deepEqual(summaryRows(card({ spent: whole, clock, session: "own" })).map((row) => row.label), ["Time", "Tokens"]);
  assert.equal(paidOf(card({ spent: whole, clock, session: "own" })), 0.4);
});

test("tests whose total is not known say only that they passed or failed", () => {
  assert.deepEqual(testsSaid({ ok: true, command: "make check" }), { text: "Passed", tone: "ok" });
  assert.deepEqual(testsSaid({ ok: false }), { text: "Failed", tone: "bad" });
  assert.deepEqual(testsSaid({ ok: true, passed: 3, failed: 0 }), { text: "3 passed", tone: "ok" });
});

test("the button of the row that waits shows only in a narrow pane whose header does not offer it", () => {
  const sheet = (name) => readFileSync(new URL(`../page/${name}`, import.meta.url), "utf8");
  assert.match(sheet("taskdata.css"), /^\.pr-acts \{ display: none; \}\n\.view-pane\.narrow \.pr-acts \{ display: flex; \}/m);
  assert.match(sheet("phone.css"), /\.view-pane\.narrow \.pr-acts \{ display: none; \}/);
});
