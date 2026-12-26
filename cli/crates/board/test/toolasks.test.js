import assert from "node:assert/strict";
import { test } from "node:test";
import { approved, asksIn, mineOf, onlyReads } from "../page/toolasks.js";
import { inboxOf } from "../page/waiting.js";

const ask = (more = {}) => ({ id: "bia:notion:5", key: "k1", who: "bia", name: "Bia Lima", tool: "notion", label: "Notion", url: "", state: "waiting", at: 5, ...more });
const may = { approve: true, drive: true, manage: true };

test("only who manages the server finds the requests in the inbox, unread until read and set aside when snoozed", () => {
  const allowed = { asks: [ask()] };
  assert.deepEqual(asksIn(allowed, { ...may, manage: false }), []);
  const asks = asksIn(allowed, may);
  const shown = (marks) => inboxOf([], { me: "ana", may, marks, now: 10, asks });
  const [item] = shown({}).open;
  assert.equal(item.card.title, "Bia Lima wants to connect Notion");
  assert.deepEqual([item.kind, item.key, item.unread], ["tool", "tool:k1", true]);
  assert.equal(shown({ read: { [item.key]: 6 } }).open[0].unread, false);
  assert.equal(shown({ snoozed: { [item.key]: 20 } }).snoozed.length, 1);
});

test("a person sees what was approved until it is connected there, beside what was refused after it", () => {
  const allowed = { asks: [ask({ state: "approved" }), ask({ at: 9, state: "refused" })] };
  const states = (tools) => mineOf(allowed, { tools }).map((each) => each.state);
  assert.deepEqual(states([]), ["approved", "refused"]);
  assert.deepEqual(states([{ name: "notion", from: "own", approved: true }]), ["refused"]);
  assert.deepEqual(states([{ name: "notion", from: "own", approved: false }]), ["approved", "refused"]);
  assert.deepEqual(states([{ name: "notion", from: "server", approved: true }]), ["approved", "refused"]);
  assert.equal(approved(allowed, "notion"), true);
  assert.equal(approved(allowed, "jira"), false);
  assert.deepEqual(mineOf(undefined, null), []);
});

test("more access is asked for once", () => {
  const url = "https://new.test/mcp";
  const allowed = { asks: [ask({ tool: "docs", url, state: "approved" })] };
  assert.equal(onlyReads(allowed, "docs").url, url);
  assert.equal(onlyReads({ asks: [...allowed.asks, ask({ tool: "docs" })] }, "docs"), null);
  assert.equal(onlyReads({ asks: [ask({ state: "approved", changes: true })] }, "notion"), null);
});
