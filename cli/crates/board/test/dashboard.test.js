import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const NOW = new Date(2026, 11, 23, 15).getTime();
Date.now = () => NOW;

const body = fakeDom();
let polls = [];
let address = "";
let answer = () => ({ calls: 0 });
const asked = [];

Object.assign(globalThis.document, { visibilityState: "visible", documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
globalThis.window.matchMedia = () => ({ matches: true, addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "#/dashboard", href: "http://localhost/", search: "", pathname: "/" };
globalThis.history = { state: null, pushState: (_state, _title, hash) => (address = hash), replaceState: (_state, _title, hash) => (address = hash) };
globalThis.requestAnimationFrame = () => 1;
globalThis.setInterval = (run) => polls.push(run);
globalThis.clearInterval = (id) => delete polls[id - 1];
globalThis.setTimeout = () => 1;
globalThis.EventSource = class {
  addEventListener() {}
  close() {}
};
globalThis.fetch = async (path) => {
  if (!path.startsWith("/api/usage")) return { ok: false, status: 503, json: async () => ({}) };
  asked.push(path);
  const said = answer(new URLSearchParams(path.split("?")[1]));
  return { ok: !said.error, status: said.error ? 500 : 200, json: async () => said };
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { mountDashboard } = await import("../page/dashboard.js");
const { METRICS } = await import("../page/dashview.js");
polls = [];

const HOUR = 3_600_000;
const settled = async () => {
  for (let turn = 0; turn < 20; turn++) await new Promise(setImmediate);
};
const usage = (cost, more = {}) => ({ calls: 4, unpriced: 0, cost, whole: true, oldest: Date.now() - 48 * HOUR, bars: Array.from({ length: 7 }, () => ({ a: [cost, 1] })), squad: [{ id: "pay", calls: 4, cost }], ...more });
const card = (id, more = {}) => ({ id, title: `Task ${id}`, column: "working", state: "running", items: [], project: "pay", owner: { id: "ana", name: "Ana Souza" }, createdAt: Date.now() - 9 * HOUR, updatedAt: Date.now(), ...more });

function done(id) {
  const now = Date.now();
  return card(id, { column: "done", state: "idle", stays: [{ column: "planning", at: now - 9 * HOUR, left: now - 60_000 }, { column: "done", at: now - 60_000 }] });
}

async function mounted(cards, hash = "#/dashboard") {
  location.hash = hash;
  asked.length = 0;
  Object.assign(state, { ready: true, cards, projects: [{ id: "pay", name: "Payments", limit: 100 }, { id: "shop", name: "Shop" }], people: [{ id: "ana", name: "Ana Souza" }] });
  const page = mountDashboard(body);
  page.update();
  await settled();
  return page;
}

const texts = (selector) => body.querySelectorAll(selector).map((each) => each.textContent);
const tile = (name) => body.querySelectorAll(".dash-tile")[METRICS.indexOf(name)];
const figures = (...names) => names.map((name) => tile(name).querySelector(".dash-value").textContent);
const MAIN = ["shipped", "cycle", "rework", "cost", "each"];
const failing = card("broken", { state: "failed", items: [{ kind: "error", id: "e", text: "boom", at: Date.now() - 2 * HOUR }] });

function gone(page) {
  page.destroy();
  body.replaceChildren();
}

test("an event changes the figures in place, and nobody is named", async () => {
  answer = () => usage(6);
  const page = await mounted([card("a"), done("b"), failing]);
  assert.deepEqual(texts(".dash-count"), ["0", "0", "2", "0", "1"]);
  assert.deepEqual(figures(...MAIN), ["1", "8h 59m", "0%", "$6.00", "$6.00"]);
  assert.deepEqual(texts(".dash-row"), ["Task brokenFailed in BuildPPayments2h"]);
  const before = asked.length;
  state.cards = [card("a"), done("b"), done("c")];
  page.update();
  assert.equal(figures("shipped")[0], "2");
  assert.equal(body.querySelector(".dash-row"), null);
  assert.equal(asked.length, before);
  assert.doesNotMatch(body.textContent, /Ana|Souza/);
  gone(page);
});

test("a figure opens its chart and goes to the address, asking for nothing again", async () => {
  answer = () => usage(6);
  const page = await mounted([done("b")], "#/dashboard?show=shipped");
  const plot = () => body.querySelector(".ug-plot").getAttribute("aria-label");
  assert.equal(plot(), "Shipped");
  const before = asked.length;
  tile("cycle").click();
  assert.equal(plot(), "Time to resolution");
  assert.equal(tile("cycle").getAttribute("aria-pressed"), "true");
  assert.equal(address, "#/dashboard?show=cycle");
  assert.equal(asked.length, before);
  gone(page);
});

test("a squad narrows the page, its cost and its address, and again shows them all", async () => {
  answer = () => usage(6);
  const page = await mounted([card("a"), card("s", { project: "shop" })]);
  assert.deepEqual(texts(".dash-name"), ["PPayments", "SShop"]);
  assert.match(texts(".dash-squad")[0], /\$6\.00 of \$100\.00 this month/);
  assert.equal(texts(".dash-count")[2], "2");
  body.querySelectorAll(".dash-name")[1].click();
  await settled();
  assert.equal(address, "#/dashboard?squad=shop");
  assert.equal(texts(".dash-count")[2], "1");
  assert.deepEqual(texts(".dash-name"), ["SShop"]);
  assert.ok(asked.some((path) => path.includes("squad=shop") && path.includes("tasks=1")));
  body.querySelector(".dash-name").click();
  await settled();
  assert.equal(address, "#/dashboard");
  assert.equal(texts(".dash-name").length, 2);
  gone(page);
});

test("a cost that cannot be read leaves every other figure, says why and is asked for again", async () => {
  answer = () => ({ error: "the usage could not be read" });
  const page = await mounted([done("b")]);
  assert.deepEqual(figures(...MAIN), ["1", "8h 59m", "0%", "–", "–"]);
  assert.match(tile("cost").textContent, /the usage could not be read/);
  answer = () => usage(6);
  tile("cost").querySelector(".btn").click();
  await settled();
  assert.deepEqual(figures("cost", "each"), ["$6.00", "$6.00"]);
  gone(page);
});

test("a price nobody knows is no zero, and calls left out of the cost are told", async () => {
  answer = () => usage(null, { unpriced: 4 });
  const page = await mounted([done("b")]);
  assert.deepEqual(figures("cost", "each"), ["–", "–"]);
  assert.match(tile("cost").textContent, /4 calls with no known price/);
  gone(page);
});

test("the cost is read again by itself only while the page is seen, and never after it closes", async () => {
  answer = () => usage(6);
  const page = await mounted([done("b")]);
  const poll = polls.filter(Boolean).at(-1);
  const count = async () => {
    asked.length = 0;
    poll();
    await settled();
    return asked.length;
  };
  assert.ok((await count()) > 0);
  document.visibilityState = "hidden";
  assert.equal(await count(), 0);
  document.visibilityState = "visible";
  gone(page);
  assert.equal(polls.filter(Boolean).length, 0);
});

test("an answer to an earlier question never replaces the one that followed", async () => {
  answer = () => usage(6);
  const page = await mounted([done("b")]);
  answer = (query) => usage(query.get("squad") === "pay" ? 2 : 9);
  body.querySelector(".dash-name").click();
  body.querySelector(".dash-name").click();
  await settled();
  assert.equal(figures("cost")[0], "$9.00");
  gone(page);
});

test("the list of what needs attention shows five and then all", async () => {
  answer = () => usage(6);
  const page = await mounted(Array.from({ length: 7 }, (_, at) => ({ ...failing, id: `f${at}` })));
  assert.equal(texts(".dash-row").length, 5);
  body.querySelector(".ug-more").click();
  assert.equal(texts(".dash-row").length, 7);
  assert.equal(document.activeElement, body.querySelectorAll(".dash-row")[5]);
  gone(page);
});

test("a bar narrows the figures to its day, and again gives the period back", async () => {
  answer = (query) => usage(query.get("until") ? 1 : 6);
  const page = await mounted([done("b")]);
  const bar = () => body.querySelector(".ug-plot").children[0];
  bar().click();
  await settled();
  assert.match(address, /^#\/dashboard\?day=\d{4}-\d\d-\d\d$/);
  assert.equal(figures("shipped")[0], "0");
  assert.equal(figures("cost")[0], "$1.00");
  assert.equal(bar().getAttribute("aria-pressed"), "true");
  bar().click();
  await settled();
  assert.equal(address, "#/dashboard");
  assert.equal(figures("cost")[0], "$6.00");
  gone(page);
});

test("the page waits for an answer before it asks again, and a failed one leaves no old bars", async () => {
  answer = () => usage(6);
  const page = await mounted([done("b")], "#/dashboard?show=cost");
  const poll = polls.filter(Boolean).at(-1);
  const drawn = () => body.querySelectorAll(".hue-0").length;
  assert.equal(drawn(), 7);
  answer = () => ({ error: "gone" });
  asked.length = 0;
  poll();
  poll();
  assert.equal(asked.length, 3);
  await settled();
  assert.equal(drawn(), 0);
  gone(page);
});

const isMonth = (query) => !query.get("edges") && !query.get("until");
const isBefore = (query) => !query.get("edges") && Boolean(query.get("until"));

test("a month or an earlier time that cannot be read takes nothing from the cost of the period", async () => {
  answer = (query) => (isMonth(query) ? { error: "gone" } : usage(6));
  let page = await mounted([done("b")], "#/dashboard?show=cost");
  assert.deepEqual(figures("cost", "each"), ["$6.00", "$6.00"]);
  assert.equal(body.querySelectorAll(".hue-0").length, 7);
  assert.doesNotMatch(texts(".dash-squad")[0], /this month/);
  gone(page);
  answer = (query) => (isBefore(query) ? { error: "gone" } : usage(6));
  page = await mounted([done("b")]);
  assert.deepEqual(figures("cost", "each"), ["$6.00", "$6.00"]);
  assert.doesNotMatch(tile("cost").textContent, /gone/);
  assert.match(texts(".dash-squad")[0], /\$6\.00 of \$100\.00 this month/);
  gone(page);
});

test("a period that cannot be read leaves the month's limits, read to the end", async () => {
  let months = 0;
  answer = (query) => {
    if (!isMonth(query)) return { error: "gone" };
    months += 1;
    return usage(months < 3 ? 2 : 6, { whole: months > 2 });
  };
  const page = await mounted([done("b")]);
  assert.match(tile("cost").textContent, /gone/);
  assert.deepEqual(figures("cost", "each"), ["–", "–"]);
  assert.match(texts(".dash-squad")[0], /\$6\.00 of \$100\.00 this month/);
  assert.equal(months, 3);
  gone(page);
});

test("the three costs are asked for at once", async () => {
  answer = () => usage(6);
  location.hash = "#/dashboard";
  asked.length = 0;
  const page = mountDashboard(body);
  page.update();
  assert.equal(asked.length, 3);
  await settled();
  assert.equal(asked.length, 3);
  gone(page);
});

test("a hidden page asks for no cost whatever changes, and asks as soon as it is seen", async () => {
  document.visibilityState = "hidden";
  answer = () => usage(6);
  const page = await mounted([done("b")]);
  assert.equal(asked.length, 0);
  document.visibilityState = "visible";
  polls.filter(Boolean).at(-1)();
  await settled();
  assert.equal(asked.length, 3);
  assert.equal(figures("cost")[0], "$6.00");
  gone(page);
});

test("a reading in parts stops when the page is hidden and is taken up when it is seen again", async () => {
  answer = () => {
    if (asked.length === 3) document.visibilityState = "hidden";
    return usage(2, { whole: false });
  };
  const page = await mounted([done("b")]);
  assert.equal(asked.length, 3);
  document.visibilityState = "visible";
  answer = () => usage(6);
  polls.filter(Boolean).at(-1)();
  await settled();
  assert.equal(asked.length, 6);
  assert.equal(figures("cost")[0], "$6.00");
  gone(page);
});

test("a usage never read whole is said, compared with nothing and asked once at each turn", async () => {
  answer = () => usage(6, { whole: false, squad: [] });
  const page = await mounted([done("b")]);
  assert.match(tile("cost").textContent, /The oldest usage was not read/);
  assert.doesNotMatch(tile("each").textContent, /[+−]/);
  assert.doesNotMatch(texts(".dash-squad")[1], /\$/);
  asked.length = 0;
  polls.filter(Boolean).at(-1)();
  await settled();
  assert.equal(asked.length, 3);
  gone(page);
});

const work = (more = {}) => ({ tasks: 2, turns: 4, touched: 1, steps: 9, compactions: 1, calls: 50, errors: 3, blocked: 1, reads: 4, writes: 0, prompt: 2_000_000, cacheable: 1000, cached: 950, output: 40_000, reasoning: 1200, opened: 3, merged: 2, closed: 1, reviews: [HOUR, 3 * HOUR, 2 * HOUR], stops: { error: 1, interrupted: 0, question: 3, permission: 0 }, ...more });

test("every figure of the agent, the task, the delivery and the application is on the page at once", async () => {
  answer = (query) => usage(6, query.get("work") ? { work: { total: work(isBefore(query) ? { cached: 900 } : {}), bars: Array.from({ length: 7 }, () => work()) } } : {});
  const page = await mounted([{ ...done("b"), added: 30, removed: 10 }]);
  assert.deepEqual(texts(".ug-name"), ["Now", "Agent", "Task", "Delivery", "Application", "Squads"]);
  assert.deepEqual(figures(...METRICS), ["95%", "2M", "~1.2K", "40K", "4.5", "50", "6%", "2%", "25%", "0.5", "0", "2", "1", "100%", "$6.00", "$6.00", "8h 59m", "8h 59m", "Question", "3", "67%", "0%", "0%", "2h", "30", "10", "20"]);
  assert.match(tile("cache").textContent, /\+5 points$/);
  assert.match(tile("stops").textContent, /75%$/);
  assert.equal(tile("cache").getAttribute("aria-pressed"), "true");
  assert.equal(body.querySelectorAll(".hue-0").length, 7);
  const holder = () => body.querySelector(".ug-chart").parentNode;
  const first = holder();
  assert.ok(first.contains(tile("cache")));
  tile("pulls").click();
  assert.ok(holder() !== first && holder().contains(tile("pulls")));
  assert.equal(body.querySelectorAll(".ug-chart").length, 1);
  gone(page);
});

test("a figure nobody could measure is a dash and never a zero", async () => {
  const none = work({ tasks: 0, turns: 0, calls: 0, cacheable: 0, merged: 0, closed: 0, reviews: [], stops: { error: 0, interrupted: 0, question: 0, permission: 0 } });
  answer = () => usage(6, { work: { total: none, bars: [] } });
  const page = await mounted([]);
  assert.deepEqual(figures("cache", "steps", "errors", "human", "accepted", "review", "stops", "resolved"), Array(8).fill("–"));
  gone(page);
});
