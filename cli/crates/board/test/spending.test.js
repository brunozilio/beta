import assert from "node:assert/strict";
import { test } from "node:test";
import { byMaker, makerOf, modelTitle } from "../page/makers.js";
import { usageChart } from "../page/spendingchart.js";
import { chosenIn, readUsage, usagePath, usageQuery } from "../page/spendingquery.js";
import { accountName, accountOf, chartOf, costOf, modelMenu, perTask, planOf, shownCost, topOf, unpricedSaid } from "../page/spendingview.js";
import { fakeDom } from "./fakedom.js";

fakeDom();

const noon = new Date(2026, 11, 21, 12, 30);
const day = (date) => new Date(2026, 11, date).getTime();
const who = { me: "ana", nameOf: (id) => (id === "bia" ? "Bia Castro" : id) };

test("the filters live in the address and come back from it, a wrong one left out", () => {
  const filter = readUsage("#/settings/usage?who=sso%3A1&account=own%3Akiro%3Asso%3A1&model=claude-opus-5-6&when=7&day=2026-12-20");
  assert.deepEqual(filter, { who: "sso:1", squad: "", account: "own:kiro:sso:1", model: "claude-opus-5-6", when: "7", day: "2026-12-20" });
  assert.deepEqual(readUsage(`#/settings/usage?${usageQuery(filter)}`), filter);
  const blank = readUsage("#/settings/usage?when=soon&day=x");
  assert.equal(usageQuery(blank), "");
  assert.equal(chosenIn(blank), false);
  assert.equal(chosenIn({ ...blank, model: "-" }), true);
});

test("the usage is asked for its period, or for the day chosen, always with the bars of the whole period", () => {
  const edges = [day(19), day(20), day(21), day(22)];
  const asked = (filter) => Object.fromEntries(new URLSearchParams(usagePath({ ...readUsage(""), ...filter }, edges, noon).split("?")[1]));
  assert.deepEqual(asked({ when: "7", squad: "pay" }), { squad: "pay", since: String(day(15)), edges: edges.join(",") });
  assert.deepEqual(asked({ day: "2026-12-20" }), { since: String(day(20)), until: String(day(21)), edges: edges.join(",") });
  assert.equal(usagePath({ ...readUsage(""), when: "all" }, [], noon), "/api/usage");
});

test("a model belongs to the company that makes it, whatever account it runs on", () => {
  const maker = (id) => makerOf(id).name;
  assert.deepEqual(["claude-opus-5.6", "gpt-5.2-codex", "o3", "gemini-3-pro", "grok-5", "auto", ""].map(maker), ["Anthropic", "OpenAI", "OpenAI", "Google", "xAI", "", ""]);
  const rows = [{ id: "x", name: "auto" }, { id: "g", name: "gpt-5.2" }, { id: "o", name: "claude-opus-5.6" }, { id: "s", name: "claude-sonnet-5-6" }];
  assert.deepEqual(byMaker(rows).map((group) => [group.maker.id, group.rows.map((row) => row.id)]), [["anthropic", ["o", "s"]], ["openai", ["g"]], ["other", ["x"]]]);
});

test("two models with the same short name are told apart by their whole one", () => {
  const rows = [{ name: "claude-opus-5-6" }, { name: "claude-opus-5-6-fast" }, { name: "claude-haiku-5-5" }];
  assert.deepEqual(rows.map((row) => modelTitle(row, rows)), ["claude-opus-5-6", "claude-opus-5-6-fast", "Haiku 5.5"]);
});

test("the model menu is searched by the model and by its maker and marks the one chosen", () => {
  const picked = [];
  const rows = [{ id: "claude-opus-5-6", name: "claude-opus-5.6", cost: 2, tokens: 9 }, { id: "-", name: "", cost: null, tokens: 1200 }];
  const [anthropic, other] = modelMenu(rows, "claude-opus-5-6", (id) => picked.push(id));
  assert.deepEqual([anthropic.label, anthropic.items[0].label, anthropic.items[0].on, anthropic.items[0].side], ["Anthropic", "Opus 5.6", true, "$2.00"]);
  assert.match(anthropic.items[0].match, /Anthropic/);
  assert.deepEqual([other.items[0].label, other.items[0].side], ["Model not recorded", "1.2K tokens"]);
  other.items[0].run();
  assert.deepEqual(picked, ["-"]);
});

test("an account says whose it is only when its provider has another, and never guesses", () => {
  const all = ["server:claude", "own:claude:ana", "own:claude:bia", "unknown:claude", "server:kiro"];
  assert.deepEqual(all.map((id) => accountName(id, all, who)), ["Claude · Everyone", "Claude · Only me", "Claude · Bia Castro", "Claude · Not recorded", "Kiro"]);
  assert.equal(accountName("unknown:-", all, who), "Account not recorded");
  assert.deepEqual(accountOf("own:kiro:sso:1"), { from: "own", provider: "kiro", person: "sso:1" });
});

test("a plan is shown only for an account this page can read", () => {
  const mine = { id: "claude", connected: true, from: "own" };
  const lent = { id: "kiro", connected: true, from: "server" };
  const shared = { id: "claude", connected: true, from: "server" };
  const plans = { own: [mine, lent], server: [shared], me: "ana" };
  assert.equal(planOf("own:claude:ana", plans), mine);
  assert.equal(planOf("own:claude:bia", plans), null);
  assert.equal(planOf("server:claude", plans), shared);
  assert.equal(planOf("server:kiro", { ...plans, server: null }), lent);
  assert.equal(planOf("unknown:claude", plans), null);
});

test("a call with no known price is never shown as costing nothing", () => {
  assert.equal(costOf({ cost: null, credits: null }), "");
  assert.equal(shownCost({ cost: null, credits: null, tokens: 1200 }), "1.2K tokens");
  assert.equal(shownCost({ cost: null, credits: 3, tokens: 1200 }), "3 credits");
  assert.equal(perTask({ priced: 0, tasked: { cost: null } }), "–");
  assert.equal(perTask({ priced: 2, tasked: { cost: 5 } }), "$2.50");
  assert.equal(unpricedSaid({ unpriced: 0 }), "");
  assert.match(unpricedSaid({ unpriced: 2 }), /^2 calls with no known price/);
});

test("the chart keeps the colour of an account whatever the filters leave and folds the rest", () => {
  const series = ["a", "b", "c", "d", "e"];
  const drawn = chartOf({ series, bars: [{ b: [2, 9], d: [1, 1], e: [0.5, 1] }, {}] });
  assert.deepEqual(drawn.parts.map((part) => [part.id, part.look]), [["b", "hue-1"], ["rest", "hue-rest"]]);
  assert.deepEqual(drawn.bars, [[2, 1.5], [0, 0]]);
  const bare = chartOf({ series, bars: [{ a: [null, 7] }] });
  assert.deepEqual([bare.priced, bare.bars], [false, [[7]]]);
});

test("the scale ends at a round figure at or above the highest bar", () => {
  assert.deepEqual([0, 0.03, 1, 1.2, 23, 260, 7.4].map(topOf), [1, 0.05, 1, 2, 25, 500, 10]);
});

test("the chart says its amounts as it is told to, and a bar with nothing known has no height and no figure", () => {
  const day = (date) => new Date(2026, 11, date).getTime();
  const chart = usageChart(() => {});
  const labels = () => chart.element.querySelectorAll("[aria-pressed]").map((bar) => bar.getAttribute("aria-label").split(": ")[1]);
  const drawn = { priced: true, parts: [{ id: "a", look: "hue-0" }], bars: [[2], [null], [0]] };
  chart.show([day(19), day(20), day(21), day(22)], drawn, { chosen: -1, nameOf: () => "" });
  assert.equal(labels()[0].startsWith("$2.00"), true);
  assert.deepEqual(labels().slice(1), ["–", "$0.00"]);
  const kind = { name: () => "Shipped per day", said: (count) => `${count} done`, short: String, top: () => 4 };
  chart.show([day(19), day(20), day(21), day(22)], drawn, { chosen: -1, nameOf: () => "Shop", kind });
  assert.equal(chart.element.querySelector(".ug-plot").getAttribute("aria-label"), "Shipped per day");
  assert.equal(labels()[0], "2 done, Shop 2 done");
  assert.deepEqual(chart.element.querySelectorAll(".hue-0").map((bar) => bar.style.height), ["50%"]);
});
