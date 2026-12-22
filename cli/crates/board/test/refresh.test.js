import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const asked = [];
const frames = [];
const accounts = [
  { id: "claude", label: "Claude", connected: true, from: "own", windows: [], calls: 0 },
  { id: "grok", label: "Grok", connected: false, windows: [], calls: 0 },
];
Object.assign(globalThis.document, { documentElement: element("html"), addEventListener() {}, removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
globalThis.window.matchMedia = () => ({ matches: true, addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.location = { hash: "", href: "http://localhost/", search: "", pathname: "/" };
globalThis.requestAnimationFrame = (work) => frames.push(work);
globalThis.setInterval = () => 1;
globalThis.setTimeout = () => 1;
globalThis.EventSource = class {
  close() {}
};
globalThis.fetch = async (path) => {
  asked.push(path);
  const known = path.startsWith("/api/accounts");
  return { ok: known, status: known ? 200 : 503, json: async () => (known ? { accounts, tools: [], catalogue: [] } : {}) };
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { mountSettings } = await import("../page/settings.js");
const settled = () => new Promise((done) => setImmediate(done));

function mounted(allowed) {
  state.allowed = allowed;
  const root = element("main");
  body.append(root);
  state.view = { name: "settings", id: "accounts" };
  const view = mountSettings(root);
  view.update();
  return { root, view };
}

const names = (root) => root.querySelectorAll(".set-open").map((each) => each.getAttribute("data-keep") || each.dataset.keep);
const button = (root) => root.querySelectorAll(".btn").find((each) => each.textContent === "Connect account");

test("the accounts opened by a refresh may be added to once the permissions arrive", async () => {
  const { root, view } = mounted({ providers: false, tools: false, shared: true, sandboxed: true, own: true });
  state.may = { ...state.may, manage: false };
  view.update();
  await settled();
  assert.deepEqual(names(root), ["own:ai:claude"]);
  assert.equal(button(root), undefined);
  state.allowed = { providers: true, tools: true, shared: true, sandboxed: true, own: true };
  view.update();
  await settled();
  assert.ok(button(root));
  view.destroy();
});

test("the accounts opened before the server said whose they are become everyone's", async () => {
  const { root, view } = mounted({ providers: false, tools: false, shared: true, sandboxed: true, own: true });
  state.may = { ...state.may, manage: true };
  await settled();
  state.allowed = { ...state.allowed, own: false };
  view.update();
  await settled();
  assert.deepEqual(names(root), ["server:ai:claude"]);
  view.destroy();
});

test("opening the accounts takes what the server kept, for the person and for everyone", async () => {
  asked.length = 0;
  state.may = { ...state.may, manage: true };
  const { root, view } = mounted({ providers: true, tools: true, shared: true, sandboxed: true, own: true });
  await settled();
  const about = asked.filter((path) => path.startsWith("/api/accounts"));
  assert.ok(about.some((path) => path.includes("of=server&listed=1")));
  assert.ok(about.some((path) => path.startsWith("/api/accounts?of=server&language")));
  assert.ok(!about.some((path) => path.includes("fresh")), about.join(" "));
  assert.deepEqual(names(root), ["own:ai:claude", "server:ai:claude"]);
  view.destroy();
});
