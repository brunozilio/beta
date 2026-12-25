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

async function opened(password) {
  const root = element("main");
  body.append(root);
  const api = async (method, path) => (asked.push(`${method} ${path}`), { id: "ana", name: "Ana", given: "ana", display: "", photo: "", email: "", password });
  mountProfile(root, { ask: async () => null, api, toast() {}, back() {} });
  await new Promise((done) => setImmediate(done));
  const parts = root.querySelectorAll(".pro-line");
  return { shown: parts.filter((each) => !each.hidden).map((each) => each.getAttribute("aria-label")), root };
}

test("an open page that nobody touches says it is in use only once", () => {
  assert.deepEqual(asked.filter((each) => each === "POST /api/stay"), ["POST /api/stay"]);
});

test("a person who signs in with a password here changes it in their profile, and nobody else is offered to", async () => {
  assert.deepEqual((await opened(true)).shown, ["Photo", "Name", "Email", "Language", "Theme", "Password"]);
  assert.deepEqual((await opened(false)).shown, ["Photo", "Name", "Email", "Language", "Theme"]);
});

test("the profile asks the server only for the profile", async () => {
  asked.length = 0;
  await opened(true);
  assert.deepEqual(asked, ["GET /api/profile"]);
});
