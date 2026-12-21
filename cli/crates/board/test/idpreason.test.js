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
  close() {}
};
globalThis.fetch = async (path, asked = {}) => {
  const read = path.startsWith("/api/company?") && (asked.method || "GET") === "GET";
  return { ok: read, status: read ? 200 : 400, json: async () => (read ? told : { error: REASON }) };
};

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { mountIdp } = await import("../page/idp.js");
const settled = () => new Promise((done) => setImmediate(done));
const button = (root, label) => root.querySelectorAll(".btn").find((each) => each.textContent === label);
const shown = (root) => root.querySelectorAll(".idp-result").length + root.querySelectorAll(".set-problem").length;

test("a refused test and then a refused save show the server's reason once", async () => {
  const root = element("main");
  body.append(root);
  mountIdp(root);
  await settled();
  button(root, "Test sign-in").click();
  await settled();
  assert.equal(root.querySelector(".idp-result").textContent, REASON);
  assert.equal(shown(root), 1);
  const issuer = root.querySelector(".input");
  issuer.value = "https://id.other.com";
  issuer.dispatchEvent(new Event("input"));
  button(root, "Save").click();
  await settled();
  assert.equal(root.querySelector(".set-problem").textContent, REASON);
  assert.equal(shown(root), 1);
  button(root, "Test sign-in").click();
  await settled();
  assert.equal(shown(root), 1);
});
