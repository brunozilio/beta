import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

fakeDom();
globalThis.document.visibilityState = "visible";
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.setTimeout = () => 1;
globalThis.clearTimeout = () => {};
const sent = [];
globalThis.engineering = { sent, cards: [], told: null, opened: [] };
const app = `data:text/javascript,${encodeURIComponent(`const it = globalThis.engineering;
export const state = { get cards() { return it.cards; }, may: { manage: true } };
export const api = async (method, path, body) => { it.sent.push([method, path, body]); if (it.fails) throw new Error("no answer"); return it.told; };
export const attempt = (work) => work();
export const card = (id) => it.cards.find((each) => each.id === id);
export const open = (view) => it.opened.push(view);
export const render = () => {};
export const toast = () => {};`)}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context)) });

const { mountEngineer } = await import("../page/engineer.js");
const { nextOf, titleOf, waitingOn } = await import("../page/engineerview.js");

const it = globalThis.engineering;
const settled = () => new Promise((done) => setImmediate(done));
const case_ = (key, phase, more = {}) => ({ key, phase, state: "open", kind: "fail", tool: "Edit", why: "not found", times: 2, last: 1, card: "", ...more });
const words = (node) => node.textContent;
const buttons = (root) => root.querySelectorAll(".btn").map((each) => each.textContent);
const press = (root, label) => root.querySelectorAll(".btn").find((each) => each.textContent === label).click();

async function mounted(cases, cards = [], more = {}) {
  Object.assign(it, { cards, fails: false, opened: [], told: { paused: false, spent: 1.5, limit: 20, cases, ...more } });
  sent.length = 0;
  const [root, tools] = [element("main"), element("div")];
  const page = mountEngineer(root, {}, tools);
  await settled();
  return { root, tools, page };
}

test("a card says what its case needs next", () => {
  const pull = (more) => ({ state: "idle", pull: { state: "OPEN", number: 7, mergeable: "MERGEABLE", checks: "passing", ...more } });
  assert.equal(nextOf({ state: "idle", added: 3 }), "approve");
  assert.equal(nextOf({ state: "idle", added: 0, removed: 0 }), "none");
  assert.equal(nextOf({ state: "waiting", added: 3 }), "open");
  assert.equal(nextOf({ state: "failed" }), "open");
  assert.equal(nextOf(undefined), "open");
  assert.equal(nextOf(pull({})), "merge");
  assert.equal(nextOf(pull({ checks: "pending" })), "wait");
  assert.equal(nextOf(pull({ mergeable: "UNKNOWN" })), "wait");
  assert.equal(nextOf(pull({ mergeable: "CONFLICTING" })), "open");
  assert.equal(nextOf(pull({ checks: "failing" })), "open");
});

test("the sidebar counts only the engineer's tasks that wait for a person", () => {
  const card = (more) => ({ engineer: "fail:Edit:x", column: "review", state: "idle", ...more });
  assert.equal(waitingOn([card(), card({ state: "running" }), card({ column: "done" }), card({ engineer: "" }), card({ lane: { stage: "working" } })]), 1);
});

test("a case is named by what the engineer found, and before that by its tool", () => {
  assert.equal(titleOf(case_("a", "yours", { said: { title: "Drawings are refused" } })), "Drawings are refused");
  assert.equal(titleOf(case_("a", "line")), "Edit fails");
  assert.equal(titleOf(case_("a", "line", { kind: "loop" })), "Edit repeats and does not move on");
});

test("the case that waits stands first with what happens today, with the fix and its lines", async () => {
  const said = { title: "Drawings are refused", today: "Every first one fails.", fixed: "The first one shows." };
  const { root } = await mounted([case_("a", "yours", { card: "c", said }), case_("b", "line")], [{ id: "c", engineer: "a", state: "idle", added: 96, removed: 8, tests: { ok: true } }]);
  const shown = words(root.querySelector(".eng-case"));
  for (const part of ["Drawings are refused", "Every first one fails.", "The first one shows.", "+96", "−8", "2 times"]) assert.ok(shown.includes(part), part);
  assert.deepEqual(buttons(root.querySelector(".eng-case")), ["Approve", "Ask for a change", "Dismiss"]);
  press(root, "Ask for a change");
  assert.deepEqual(it.opened, [{ name: "card", id: "c" }]);
});

test("approving opens the pull request of that task and nothing is merged by it", async () => {
  const { root } = await mounted([case_("a", "yours", { card: "c" })], [{ id: "c", engineer: "a", state: "idle", added: 1, removed: 0 }]);
  press(root, "Approve");
  await settled();
  assert.ok(sent.some(([method, path]) => method === "POST" && path === "/api/cards/c/deliver"));
  assert.ok(!sent.some(([, path]) => path.endsWith("/merge")));
});

test("the cases that wait are gone through one at a time", async () => {
  const { root } = await mounted([case_("a", "yours", { tool: "Edit" }), case_("b", "yours", { tool: "Read" })]);
  const step = (name) => root.querySelectorAll(".icon-btn").find((each) => each.getAttribute("aria-label") === name).click();
  assert.ok(words(root.querySelector(".eng-case")).includes("Edit fails"));
  step("Next case");
  assert.ok(words(root.querySelector(".eng-case")).includes("Read fails"));
  step("Next case");
  assert.ok(words(root.querySelector(".eng-case")).includes("Edit fails"));
});

test("a case in the queue opens to start now or be dismissed", async () => {
  const { root } = await mounted([case_("b", "line")]);
  assert.ok(root.querySelector(".in-clear"));
  root.querySelector(".eng-row").click();
  press(root, "Start now");
  await settled();
  assert.deepEqual(sent.find(([method]) => method === "POST"), ["POST", "/api/server/engineer", { key: "b", act: "start" }]);
});

test("the engineer is paused from the head, which says what it spent", async () => {
  const { tools } = await mounted([]);
  assert.match(words(tools), /1\.50.*20\.00 in 24 h/);
  press(tools, "Pause");
  await settled();
  assert.deepEqual(sent.find(([method]) => method === "PUT"), ["PUT", "/api/server/engineer", { paused: true }]);
});

test("a page that cannot be read says so and tries again", async () => {
  Object.assign(it, { cards: [], fails: true });
  const root = element("main");
  mountEngineer(root, {}, element("div"));
  await settled();
  assert.ok(words(root).includes("no answer"));
  Object.assign(it, { fails: false, told: { paused: false, spent: 0, limit: 20, cases: [] } });
  press(root, "Try again");
  await settled();
  assert.ok(root.querySelector(".in-clear"));
});
