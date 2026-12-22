import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { speak } from "../page/words.js";

fakeDom();
const { covered, receipt, receiptOf, rowsOf, wordsOf } = await import("../page/receipt.js");

const AT = Date.UTC(2026, 5, 10, 12);
const item = (id, kind, more = {}) => ({ id, kind, at: AT - 1000, ...more });
const pulled = (id, event, more = {}) => item(id, "pull", { event, number: 7, ...more });
const RESULT = "Support can refund part of an order. The amount is checked against what was paid.";
const built = [item("u", "user", { text: "Refund part" }), item("r", "result", { text: RESULT }), pulled("o", "opened")];
const pull = { number: 7, state: "MERGED", url: "https://github.com/acme/shop/pull/7", additions: 17, deletions: 4 };
const card = (more = {}) => ({ id: "c", title: "Partial refunds", column: "done", state: "idle", planState: "accepted", items: [...built, pulled("m", "merged", { at: AT })], pull, ...more });
const later = (...items) => card({ items: [...card().items, ...items.map((each) => ({ ...each, at: AT + 5 }))] });
const said = (rows) => rows.map(([name, value]) => [name, [value].flat().map((each) => each.textContent ?? each).join("; ")]);

test("a task merged and at rest has a receipt, and one still open, stopped, failed or waiting has none", () => {
  assert.equal(receiptOf(card()).key, `receipt:${AT}`);
  assert.equal(receiptOf(card({ column: "review" })), null);
  for (const state of ["running", "waiting", "failed"]) assert.equal(receiptOf(card({ state })), null);
  for (const state of ["OPEN", "CLOSED"]) assert.equal(receiptOf(card({ pull: { ...pull, state } })), null);
  assert.equal(receiptOf(later(item("q", "ask", { status: "pending" }))), null);
  assert.equal(receiptOf(card({ items: built })), null);
});

test("every repository's pull request has to be merged", () => {
  const trees = [{ name: "api", pull }, { name: "web", pull: { ...pull, number: 8, state: "OPEN" } }];
  assert.equal(receiptOf(card({ trees })), null);
  trees[1].pull.state = "MERGED";
  const [, [, pulls]] = rowsOf(card({ trees }), AT);
  assert.deepEqual(pulls.map((each) => each.textContent), ["api #7+17−4", "web #8+17−4"]);
});

test("anything said after the delivery gives the conversation back, while a note only stands below the receipt", () => {
  for (const kind of ["user", "result", "error", "tool", "console"]) assert.equal(receiptOf(later(item("n", kind, { text: "x" }))), null, kind);
  assert.deepEqual(receiptOf(later(item("n", "note", { text: "Jira refused" }))).notes, ["n"]);
});

test("a deployment that failed is no delivery until a later one works", () => {
  const failed = pulled("f", "deployFailed", { environment: "production" });
  const deployed = pulled("d", "deployed", { environment: "production", url: "https://shop.acme.io" });
  assert.equal(receiptOf(later(failed)), null);
  assert.ok(receiptOf(later(failed, deployed)));
  assert.match(said(rowsOf(later(deployed), AT))[0].join(" "), /^Deployed production/);
});

test("a task without a pull request is delivered when moved to Done with its build answered and nothing left unmerged", () => {
  const alone = (more = {}) => card({ pull: null, stays: [{ column: "done", at: AT }], items: built.slice(0, 2), ...more });
  assert.equal(said(rowsOf(alone(), receiptOf(alone()).at))[0][0], "Done");
  assert.equal(receiptOf(alone({ added: 3, removed: 0 })), null);
  assert.equal(receiptOf(alone({ planState: "none" })), null);
  assert.equal(receiptOf(alone({ stays: [] })), null);
  assert.equal(receiptOf(alone({ items: [...built.slice(0, 2), item("u2", "user", { text: "wait" })] })), null);
});

test("the title and the line are the answer the pull request was opened with", () => {
  const items = [...built, item("r2", "result", { text: "I fixed the lint comment of the review." }), pulled("m", "merged", { at: AT })];
  assert.equal(receiptOf(card({ items })).result, RESULT);
  assert.deepEqual(wordsOf(card(), RESULT), { title: "Support can refund part of an order", line: "The amount is checked against what was paid." });
});

test("an answer that opens with a heading, a short word or a list falls back to what it does say, or to the task's title", () => {
  assert.equal(wordsOf(card(), "## Summary\n\nDone. The **refund** now takes an [amount](https://x.io).\n- one").title, "The refund now takes an amount");
  assert.deepEqual(wordsOf(card(), "Done."), { title: "Partial refunds", line: "" });
  assert.deepEqual(wordsOf(card(), "Here is what changed:\n\n- a\n- b"), { title: "Partial refunds", line: "" });
  const long = wordsOf(card(), `The endpoint ${"takes an amount and ".repeat(30)}ends.`);
  assert.equal(long.title, "Partial refunds");
  assert.ok(long.line.length <= 241 && long.line.endsWith("…"));
});

test("only the rows the task has something to say about are drawn", () => {
  assert.deepEqual(said(rowsOf(card({ pull: { number: 7, state: "MERGED" } }), AT)).map(([name]) => name), ["Merged", "Pull request"]);
  const reviews = [{ by: "bia", state: "APPROVED" }, { by: "caio", state: "CHANGES_REQUESTED" }];
  const rows = said(rowsOf(card({ pull: { ...pull, reviews }, spent: { worked: 23 * 60000, cost: 3.42 } }), AT));
  assert.deepEqual(rows.slice(1), [["Pull request", "#7+17−4"], ["Approved by", "bia"], ["Agent time", "23 min"], ["Cost", "$3.42"]]);
});

test("the button opens and hides the conversation, and closed only what came after stays in sight", () => {
  const found = receiptOf(later(item("n", "note", { text: "Jira refused" })));
  const turned = [];
  const node = receipt(card(), found, { open: false, toggle: (key) => turned.push(key) });
  const button = node.querySelector(".link");
  assert.deepEqual([button.textContent, button.getAttribute("aria-expanded")], ["See how it was made", "false"]);
  button.click();
  assert.deepEqual(turned, [found.key]);
  assert.equal(receipt(card(), found, { open: true, toggle() {} }).querySelector(".link").textContent, "Hide how it was made");
  const nodes = ["u:0", "r:0", "n:0"].map((id) => {
    const each = document.createElement("div");
    each.dataset.item = id;
    return each;
  });
  assert.deepEqual(covered(nodes, found, false), [nodes[2]]);
  assert.equal(covered(nodes, found, true), nodes);
});

test("the seal enters only while it is fresh, going on from where it was", () => {
  const seal = (elapsed) => receipt(card(), receiptOf(card()), { open: false, elapsed, toggle() {} }).querySelector(".rc-seal");
  assert.equal(seal(100).classList.contains("fresh"), true);
  assert.equal(seal(100).style.animationDelay, "-100ms");
  assert.equal(seal(320).classList.contains("fresh"), false);
  assert.equal(seal(undefined).classList.contains("fresh"), false);
});

test("the receipt speaks the person's language", () => {
  speak("pt", { "Approved by": "Aprovado por" });
  try {
    assert.equal(rowsOf(card({ pull: { ...pull, reviews: [{ by: "bia", state: "APPROVED" }] } }), AT)[2][0], "Aprovado por");
  } finally {
    speak("en", {});
  }
});
