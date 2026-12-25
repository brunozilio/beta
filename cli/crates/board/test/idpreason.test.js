import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const REASON = "o login da empresa não deixa ninguém entrar";
const told = { kind: "oidc", issuer: "https://id.acme.com", client: "agents", roles: [], everyone: "", hours: null, url: "https://agents.acme.com", places: { back: "https://agents.acme.com/api/sso/back" }, directory: { on: false }, restart: false };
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
globalThis.fetch = async () => ({ ok: false, status: 400, json: async () => ({ error: REASON }) });

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { mountIdp } = await import("../page/idp.js");
const settled = () => new Promise((done) => setImmediate(done));
const button = (root, label) => root.querySelectorAll(".btn").find((each) => each.textContent === label);
const shown = (root) => root.querySelectorAll(".idp-result").length + root.querySelectorAll(".set-problem").length;

function opened(answer) {
  const sent = [];
  const api = async (method, path) => {
    if (method === "GET") return path === "/api/company" ? told : { people: [] };
    sent.push(`${method} ${path}`);
    return answer(path);
  };
  const root = element("main");
  body.append(root);
  mountIdp(root, { api, ask: api, back: () => {} });
  const type = (value) => {
    const issuer = root.querySelector(".input");
    issuer.value = value;
    issuer.dispatchEvent(new Event("input"));
  };
  return { root, sent, type };
}

test("a sign-in that fails its test is not saved, says why once, and may still be saved", async () => {
  const { root, sent, type } = opened(async () => {
    throw new Error(REASON);
  });
  await settled();
  assert.equal(button(root, "Test and save"), undefined);
  type("https://id.other.com");
  button(root, "Test and save").click();
  await settled();
  assert.deepEqual(sent, ["POST /api/company/test"]);
  assert.equal(root.querySelector(".idp-result").textContent, REASON);
  assert.equal(shown(root), 1);
  button(root, "Save anyway").click();
  await settled();
  assert.equal(root.querySelector(".set-problem").textContent, REASON);
  assert.equal(shown(root), 1);
});

test("a sign-in that passes its test is saved at once", async () => {
  const { root, sent, type } = opened(async (path) => (path.endsWith("test") ? { reached: "id.other.com" } : { ...told, issuer: "https://id.other.com", restart: true }));
  await settled();
  type("https://id.other.com");
  button(root, "Test and save").click();
  await settled();
  await settled();
  assert.deepEqual(sent, ["POST /api/company/test", "PUT /api/company"]);
  assert.equal(button(root, "Discard"), undefined);
});
