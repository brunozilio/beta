import assert from "node:assert/strict";
import { test } from "node:test";
import { initials, shortcut, steersItself, typing, visible, wideAt } from "../page/rail.js";

test("the arrows and escape belong to the changes, a menu or a border while it holds the focus", () => {
  const inside = (selector) => ({ closest: (wanted) => (wanted.split(", ").includes(selector) ? {} : null) });
  assert.equal(steersItself("ArrowDown", inside(".changes")), true);
  assert.equal(steersItself("Escape", inside(".sel")), true);
  assert.equal(steersItself("ArrowLeft", inside("[role='separator']")), true);
  assert.equal(steersItself("y", inside(".changes")), false);
  assert.equal(steersItself("ArrowDown", inside(".timeline")), false);
  assert.equal(steersItself("Escape", null), false);
});

test("the sidebar opens wide unless it was collapsed, and starts as a rail on a narrow screen", () => {
  assert.equal(wideAt(null, 1440), true);
  assert.equal(wideAt("1", 1440), true);
  assert.equal(wideAt("0", 1440), false);
  assert.equal(wideAt("1", 700), false);
});

test("the bracket toggles the sidebar and c starts a task, never while typing or with a modifier", () => {
  const key = (key, more = {}) => ({ key, target: { tagName: "DIV" }, ...more });
  assert.equal(shortcut(key("[")), "rail");
  assert.equal(shortcut(key("c")), "compose");
  assert.equal(shortcut(key("x")), null);
  assert.equal(shortcut(key("[", { target: { tagName: "TEXTAREA" } })), null);
  assert.equal(shortcut(key("c", { target: { tagName: "DIV", isContentEditable: true } })), null);
  assert.equal(shortcut(key("[", { metaKey: true })), null);
  assert.equal(shortcut(key("[", { defaultPrevented: true })), null);
  assert.ok(typing({ tagName: "INPUT" }));
  assert.ok(!typing(null));
});

test("a person is drawn by the first letters of their first and last names", () => {
  assert.equal(initials("Ana Souza"), "AS");
  assert.equal(initials("ana.maria.souza"), "AS");
  assert.equal(initials("owner"), "OW");
  assert.equal(initials(""), "");
});

test("the task list shows issues and local tasks together, leaves done tasks out when asked and finds a task by key or title", () => {
  const cards = [
    { key: "PAY-1", title: "Refund flow", source: "jira", column: "working" },
    { title: "Local fix", source: "local", column: "done" },
  ];
  const titles = (options) => visible(cards, { hideDone: false, search: "", ...options }).map((each) => each.title);
  assert.deepEqual(titles({}), ["Refund flow", "Local fix"]);
  assert.deepEqual(titles({ hideDone: true }), ["Refund flow"]);
  assert.deepEqual(titles({ search: "pay-1" }), ["Refund flow"]);
  assert.deepEqual(titles({ search: "undefined" }), []);
});
