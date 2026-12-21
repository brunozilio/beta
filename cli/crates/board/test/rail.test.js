import assert from "node:assert/strict";
import { test } from "node:test";
import { found, grouped, initials, shortcut, steersItself, typing, visible, wideAt } from "../page/rail.js";

test("the arrows and escape belong to the changes, a menu or a border while it holds the focus", () => {
  const inside = (selector) => ({ closest: (wanted) => (wanted.split(", ").includes(selector) ? {} : null) });
  assert.equal(steersItself("ArrowDown", inside(".changes")), true);
  assert.equal(steersItself("Escape", inside(".sel")), true);
  assert.equal(steersItself("ArrowLeft", inside("[role='separator']")), true);
  assert.equal(steersItself("y", inside(".changes")), false);
  assert.equal(steersItself("ArrowDown", inside(".timeline")), false);
  assert.equal(steersItself("Escape", null), false);
});

test("the sidebar opens on the rail unless the person widened it, and stays a rail on a narrow screen", () => {
  assert.equal(wideAt(null, 1440), false);
  assert.equal(wideAt("1", 1440), true);
  assert.equal(wideAt("0", 1440), false);
  assert.equal(wideAt("1", 700), false);
});

test("the bracket toggles the sidebar and c and n write in the dock, never while typing or with a modifier", () => {
  const key = (key, more = {}) => ({ key, target: { tagName: "DIV" }, ...more });
  assert.equal(shortcut(key("[")), "rail");
  assert.equal(shortcut(key("c")), "compose");
  assert.equal(shortcut(key("n")), "write");
  assert.equal(shortcut(key("C")), null);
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

test("g and then a letter within a second goes to a place, and the letter alone does nothing", () => {
  const key = (key) => ({ key, target: { tagName: "DIV" } });
  assert.equal(shortcut(key("g")), "chord");
  assert.equal(shortcut(key("i"), 300), "go:inbox");
  assert.equal(shortcut(key("b"), 300), "go:board");
  assert.equal(shortcut(key("s"), 300), "go:projects");
  assert.equal(shortcut(key(","), 300), "go:settings");
  assert.equal(shortcut(key("i"), 1200), null);
  assert.equal(shortcut(key("i")), null);
  assert.equal(shortcut({ key: "i", target: { tagName: "INPUT" } }, 300), null);
});

test("command or control and k open the command menu even while typing, unless something took the key", () => {
  const typed = { tagName: "TEXTAREA" };
  assert.equal(shortcut({ key: "k", metaKey: true, target: typed }), "command");
  assert.equal(shortcut({ key: "K", ctrlKey: true, target: { tagName: "DIV" } }), "command");
  assert.equal(shortcut({ key: "k", metaKey: true, defaultPrevented: true, target: typed }), null);
  assert.equal(shortcut({ key: "k", metaKey: true, shiftKey: true, target: typed }), null);
  assert.equal(shortcut({ key: "k", target: { tagName: "DIV" } }), null);
});

test("the command menu finds a row by its label, its key or its group and keeps the groups in order", () => {
  const rows = [
    { group: "Tasks", label: "Refund flow", key: "PAY-12" },
    { group: "Tasks", label: "Empty cart" },
    { group: "Actions", label: "New task" },
    { group: "Go to", label: "Inbox" },
  ];
  const labels = (query) => found(rows, query).map((row) => row.label);
  assert.deepEqual(labels(""), ["Refund flow", "Empty cart", "New task", "Inbox"]);
  assert.deepEqual(labels("pay-12"), ["Refund flow"]);
  assert.deepEqual(labels(" CART "), ["Empty cart"]);
  assert.deepEqual(labels("actions"), ["New task"]);
  assert.deepEqual(labels("nothing"), []);
  assert.deepEqual(grouped(rows).map((group) => [group.label, group.items.length]), [["Tasks", 2], ["Actions", 1], ["Go to", 1]]);
});
