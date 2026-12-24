import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
const app = `data:text/javascript,${encodeURIComponent('export const state = { may: { manage: true }, cards: [], people: [{ id: "ana", name: "Ana Souza" }] }; export const open = () => {};')}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { accounts, stats, tasks, unread } = await import("../page/spendingparts.js");
const { usageChart } = await import("../page/spendingchart.js");
const { accountName, chartOf } = await import("../page/spendingview.js");

const sum = (cost) => ({ calls: 3, unpriced: 2, tokens: 1200, cost, credits: null });
const none = { calls: 0, unpriced: 0, tokens: 0, cost: null, credits: null };

test("the totals are three figures with nothing said under them", () => {
  const told = { ...sum(5), tasked: sum(5), count: 22, priced: 2 };
  assert.deepEqual(stats(told).children.map((each) => each.children.map((part) => part.textContent)), [["Estimated cost", "$5.00"], ["Tokens", "1.2K"], ["Per task", "$2.50"]]);
});

test("a task says its key and its squad, and never whose it is", () => {
  const owner = { id: "ana", name: "Ana Souza" };
  const rows = [{ ...sum(4), id: "1", key: "", title: "Ship", owner, squad: "Beta" }, { ...sum(1), id: "2", key: "PAY-7", title: "Fix", owner, squad: "Squad Pay" }];
  const [list] = tasks({ tasks: rows, deleted: none, apart: none }, false, () => {});
  assert.deepEqual(list.children.map((each) => each.textContent), ["ShipSquad Beta$4.00", "FixPAY-7 · Squad Pay$1.00"]);
});

test("an account is one row by its provider, with the limit of its plan", () => {
  const plans = { own: null, server: [{ id: "claude", connected: true, windows: [{ label: "5 hours", used: 38 }] }] };
  const list = accounts({ account: [{ ...sum(9), id: "claude" }] }, plans);
  assert.equal(list.children.length, 1);
  assert.match(list.textContent, /Claude Code5 hours: 38%\$9\.00$/);
});

test("the chart names its account even when it is the only one", () => {
  const chart = usageChart(() => {});
  const edges = [21, 22, 23].map((day) => new Date(2026, 11, day).getTime());
  chart.show(edges, chartOf({ series: ["claude"], bars: [{ claude: [2, 9] }, {}] }), { chosen: -1, nameOf: accountName });
  assert.equal(chart.element.children[0].className, "ug-legend");
  assert.equal(chart.element.children[0].textContent, "Claude Code");
  chart.show(edges, chartOf({ series: ["kiro", "openai", "grok", "claude"], bars: [{ claude: [2, 9] }, {}] }), { chosen: -1, nameOf: accountName });
  assert.equal(chart.element.children[0].textContent, "Claude Code");
});

test("the page ends with a note only while the oldest usage was not read", () => {
  assert.equal(unread({ whole: true }), null);
  assert.equal(unread({ whole: false }).textContent, "The oldest usage was not read");
});
