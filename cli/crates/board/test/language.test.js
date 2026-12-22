import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { beforeEach, test } from "node:test";
import { runInNewContext } from "node:vm";

function shelf() {
  const kept = new Map();
  return { getItem: (key) => kept.get(key) ?? null, setItem: (key, text) => kept.set(key, text), removeItem: (key) => kept.delete(key) };
}

const refused = () => {
  throw new Error("denied");
};
const sent = [];
let status = 200;

function given(local, session = shelf(), language = "en-US") {
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: local });
  Object.defineProperty(globalThis, "sessionStorage", { configurable: true, value: session });
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { language } });
}

globalThis.fetch = async (path, { method, body } = {}) => {
  sent.push([method, path, JSON.parse(body).language]);
  return { ok: status === 200 };
};
const fresh = () => import(`../../web/page/language.js?${Math.random()}`);
const PUT = (code) => ["PUT", "/api/me/language", code];

beforeEach(() => {
  sent.length = 0;
  status = 200;
});

test("what the person picked on the sign-in is saved once they are in, over what was saved", async () => {
  const [local, session] = [shelf(), shelf()];
  given(local, session);
  const page = await fresh();
  page.choose("fr");
  assert.equal(page.wanted(), "fr");
  const board = await fresh();
  assert.equal(await board.settle({ language: "pt", saved: true }), true);
  assert.deepEqual(sent, [PUT("fr")]);
  assert.equal(await board.settle({ language: "fr", saved: true }), false);
  assert.equal(sent.length, 1);
});

test("an earlier choice of this browser is saved only for who has none, and the browser's own language never", async () => {
  const local = shelf();
  given(local, shelf(), "de-DE");
  const page = await fresh();
  assert.equal(page.wanted(), "de-DE");
  assert.equal(await page.settle({ language: "de", saved: false }), false);
  assert.deepEqual(sent, []);
  local.setItem("language", "it");
  assert.equal(await page.settle({ language: "pt", saved: true }), false);
  assert.deepEqual(sent, []);
  await page.settle({ language: "it", saved: false });
  assert.deepEqual(sent, [PUT("it")]);
  local.setItem("language", "<b>");
  assert.equal(page.wanted(), "de-DE");
});

test("a choice that could not be saved is tried again, and does not ask for another drawing", async () => {
  given(shelf());
  const page = await fresh();
  page.choose("es");
  status = 503;
  assert.equal(await page.settle({ language: "pt", saved: true }), false);
  status = 200;
  assert.equal(await page.settle({ language: "pt", saved: true }), true);
  assert.deepEqual(sent, [PUT("es"), PUT("es")]);
});

test("a page whose storage is barred gets one that lasts while it is open", () => {
  const barredWindow = {};
  for (const name of ["localStorage", "sessionStorage"]) Object.defineProperty(barredWindow, name, { configurable: true, get: refused });
  const full = { getItem: () => null, setItem: refused, removeItem() {} };
  const script = readFileSync(new URL("../../web/page/storage.js", import.meta.url), "utf8");
  runInNewContext(script, { window: barredWindow });
  barredWindow.localStorage.setItem("a", 1);
  assert.equal(barredWindow.localStorage.getItem("a"), "1");
  barredWindow.localStorage.removeItem("a");
  assert.equal(barredWindow.localStorage.getItem("a"), null);
  const whole = shelf();
  const window = { localStorage: full, sessionStorage: whole };
  runInNewContext(script, { window });
  window.localStorage.setItem("a", "b");
  assert.equal(window.localStorage.getItem("a"), "b");
  assert.equal(window.sessionStorage, whole);
});
