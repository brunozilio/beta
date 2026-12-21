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
  return { root, view: mountSettings(root, { id: "accounts" }) };
}

const names = (root) => root.querySelectorAll(".set-name").map((each) => each.textContent);

test("the AI providers opened by a refresh show those not connected once the permissions arrive", async () => {
  const { root, view } = mounted({ providers: false, tools: false, shared: true, sandboxed: true, own: true });
  await settled();
  assert.deepEqual(names(root), ["Claude"]);
  state.allowed = { providers: true, tools: true, shared: true, sandboxed: true, own: true };
  view.update();
  assert.deepEqual(names(root), ["Claude", "Grok"]);
  view.destroy();
});

test("settings opened before the server said whose accounts they show ask again for the server's", async () => {
  const { root, view } = mounted({ providers: false, tools: false, shared: true, sandboxed: true, own: true });
  await settled();
  asked.length = 0;
  state.allowed = { ...state.allowed, own: false };
  view.update();
  await settled();
  assert.deepEqual(asked.filter((path) => path.startsWith("/api/accounts")), ["/api/accounts?of=server&fresh=1&language=en"]);
  assert.deepEqual(names(root), ["Claude", "Grok"]);
  assert.equal(root.children.length, 1);
  view.destroy();
});
