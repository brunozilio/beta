import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

fakeDom();
Object.assign(globalThis.document, { documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
globalThis.window.matchMedia = () => ({ matches: true, addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
globalThis.requestAnimationFrame = () => 1;
globalThis.setInterval = () => 1;
globalThis.setTimeout = () => 1;
globalThis.EventSource = class {
  addEventListener() {}
  close() {}
};

const waiting = [];
globalThis.fetch = async (path) => {
  if (!path.startsWith("/api/accounts")) return { ok: false, status: 503, json: async () => ({}) };
  return new Promise((answer) => waiting.push({ path, answer }));
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { accountDetail, accountRow } = await import("../page/accountrows.js");
const { mountAccounts } = await import("../page/accounts.js");
const { mountHome } = await import("../page/home.js");
const { createPulse } = await import("../page/pulse.js");

const early = { accounts: [{ id: "claude", label: "Claude", connected: true, from: "server", reading: true }], tools: [], catalog: [] };
const whole = { accounts: [{ id: "claude", label: "Claude", connected: true, from: "server", calls: 0, plan: "Max", windows: [] }], tools: [], catalog: [] };
const settled = () => new Promise((done) => setImmediate(done));

function answer(listed, told, status = 200) {
  const at = waiting.findIndex((each) => each.path.startsWith("/api/accounts") && each.path.includes("listed=1") === listed);
  assert.ok(at >= 0, `nothing asked with listed ${listed}`);
  waiting.splice(at, 1)[0].answer({ ok: status === 200, status, json: async () => told });
  return settled();
}

function opened(mount) {
  const pulse = createPulse();
  const box = element("div");
  globalThis.document.body.append(box);
  const pane = mount(box, { pulse, visit() {}, back() {}, known: {}, api: () => new Promise(() => {}) });
  pulse.load("accounts");
  return { box, pane, pulse };
}

beforeEach(() => {
  waiting.length = 0;
  state.may = { ...state.may, drive: true, manage: false };
  state.allowed = { tools: false, own: false };
});

test("the accounts show as soon as they are listed and are completed when the providers answer", async () => {
  const { box, pane } = opened(mountAccounts);
  assert.equal(box.querySelectorAll(".set-open").length, 0);
  await answer(true, early);
  assert.equal(box.querySelectorAll(".set-open").length, 1);
  assert.match(box.textContent, /Claude.*Loading…/);
  await answer(false, whole);
  assert.match(box.textContent, /Claude.*Max/);
  assert.doesNotMatch(box.textContent, /Loading…/);
  pane.destroy();
});

test("a list that arrives after the whole answer never takes its place", async () => {
  const { pulse, pane } = opened(mountAccounts);
  await answer(false, whole);
  await answer(true, early);
  assert.deepEqual(pulse.of("accounts"), { value: whole });
  pane.destroy();
});

test("the list stays with the problem when the whole answer fails, and trying again asks only for that", async () => {
  const { box, pane } = opened(mountAccounts);
  await answer(true, early);
  await answer(false, { error: "no answer" }, 500);
  assert.equal(box.querySelectorAll(".set-open").length, 1);
  assert.match(box.querySelector(".set-broken").textContent, /no answer/);
  assert.doesNotMatch(box.textContent, /Loading…/);
  box.querySelector(".set-broken").children[1].click();
  assert.deepEqual(waiting.map((each) => each.path.includes("listed=1")), [false]);
  await answer(false, whole);
  assert.equal(box.querySelector(".set-broken"), null);
  pane.destroy();
});

test("an account being read does not say it was not used, nor does one that could not be read", () => {
  const does = { busy: false };
  const row = (account) => ({ key: "k", kind: "ai", who: "server", id: "claude", name: "Claude", account });
  const said = (account) => accountDetail(row(account), {}, does).textContent;
  assert.equal(said(early.accounts[0]), "Loading…");
  assert.equal(said({ ...early.accounts[0], reading: undefined }), "");
  assert.equal(said(whole.accounts[0]), "Max · Not used in 30 days");
  assert.match(accountRow(row(early.accounts[0]), false, () => {}, false).textContent, /Loading…/);
});

test("the overview has nothing to solve only after the whole answer", async () => {
  const { box, pane, pulse } = opened(mountHome);
  pulse.learn("keys", { owner: true });
  pulse.learn("chrome", { allowed: false, browsers: [] });
  await answer(true, early);
  assert.match(box.textContent, /Claude.*Loading…/);
  assert.equal(box.querySelector(".home-calm"), null);
  await answer(false, whole);
  assert.ok(box.querySelector(".home-calm"));
  pane.destroy();
});
