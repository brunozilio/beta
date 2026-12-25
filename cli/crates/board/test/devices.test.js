import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const asked = [];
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
globalThis.fetch = async (path, { method = "GET" } = {}) => {
  asked.push(`${method} ${path.split("?")[0]}`);
  return { ok: false, status: 503, json: async () => ({}) };
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

await import("../page/app.js");
const { mountProfile } = await import("../page/profile.js");

async function pressed(ended) {
  const root = element("main");
  body.append(root);
  const said = [];
  const sent = [];
  const ask = async (method, path) => (sent.push(`${method} ${path}`), ended === null ? null : { ended });
  mountProfile(root, { ask, toast: (text) => said.push(text), api: async () => Promise.reject(new Error("off")), pulse: { of: () => ({}), hear: () => () => {}, load() {} }, back() {} });
  const button = root.querySelectorAll(".btn").find((each) => each.textContent === "Sign out of other devices");
  const event = new Event("click");
  button.dispatchEvent(event);
  await new Promise((done) => setImmediate(done));
  return { said, sent, button };
}

test("a person signs out of their other devices from their profile and is told how many there were", async () => {
  const two = await pressed(2);
  assert.deepEqual(two.sent, ["POST /api/leave/others"]);
  assert.deepEqual(two.said, ["Signed out of 2 other devices"]);
  assert.equal(two.button.disabled, false);
  assert.deepEqual((await pressed(1)).said, ["Signed out of 1 other device"]);
  assert.deepEqual((await pressed(0)).said, ["No other device was signed in"]);
  assert.deepEqual((await pressed(null)).said, []);
});

test("an open page that nobody touches says it is in use only once", () => {
  assert.deepEqual(asked.filter((each) => each === "POST /api/stay"), ["POST /api/stay"]);
});
