import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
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

const hers = { name: "Ana", email: "7+ana@users.noreply.github.com" };
const connected = { connected: true, login: "ana", from: "own", own: true, pending: null, author: hers };
let hub = connected;
globalThis.fetch = async (path) => (path.split("?")[0] === "/api/github" ? { ok: true, status: 200, json: async () => hub } : { ok: false, status: 503, json: async () => ({}) });

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { mountAccounts } = await import("../page/accounts.js");

const settled = () => new Promise((done) => setImmediate(done));

async function opened(ask = async () => null) {
  const sent = [];
  const heard = [];
  const box = element("main");
  body.append(box);
  const pulse = { of: () => ({ value: { accounts: [], tools: [], catalog: [] } }), hear: (each) => (heard.push(each), () => {}), load() {}, learn() {} };
  const asks = (method, path, given) => (sent.push([method, path, given]), ask(given));
  const pane = mountAccounts(box, { ask: asks, pulse, visit() {}, back() {} });
  await settled();
  const open = () => {
    box.querySelectorAll(".icon-btn").find((each) => each.getAttribute("data-keep") === "hub").click();
    body.querySelectorAll(".sel-row").find((each) => each.textContent === "Commit author").click();
  };
  const fields = () => box.querySelectorAll(".input");
  const write = async (at, text) => {
    fields()[at].value = text;
    fields()[at].dispatchEvent(new Event("change"));
    await settled();
  };
  return { box, pane, sent, open, fields, write, repaint: () => heard.forEach((each) => each("accounts")) };
}

beforeEach(() => {
  hub = connected;
  document.activeElement = body;
  state.may = { ...state.may, drive: true, manage: false };
  state.allowed = { providers: true, tools: true, own: true };
});

test("the menu of GitHub opens the name and the email of the commits, already filled in", async () => {
  const { box, pane, open, fields } = await opened();
  assert.equal(fields().length, 0);
  open();
  assert.deepEqual(fields().map((each) => each.value), [hers.name, hers.email]);
  assert.match(box.textContent, /Name on commits.*Email on commits/);
  pane.destroy();
});

test("without a GitHub connected there is no author to change", async () => {
  hub = { connected: false, login: "", from: "server", own: true, author: null, pending: { url: "https://github.com/login/device", code: "AB12-CD34", problem: "" } };
  const { pane, fields } = await opened();
  assert.equal(fields().length, 0);
  pane.destroy();
});

test("a field saves when it is left, and what is emptied shows the account's again", async () => {
  const answer = async ({ name, email }) => ({ ...connected, author: { name: name || hers.name, email: email || hers.email } });
  const { box, pane, sent, open, fields, write } = await opened(answer);
  open();
  await write(0, " Ana Lima ");
  await write(1, "ana@example.com");
  await write(0, "");
  assert.deepEqual(sent, [
    ["PUT", "/api/github/author", { name: "Ana Lima", email: hers.email }],
    ["PUT", "/api/github/author", { name: "Ana Lima", email: "ana@example.com" }],
    ["PUT", "/api/github/author", { name: "", email: "ana@example.com" }],
  ]);
  assert.deepEqual(fields().map((each) => each.value), ["Ana", "ana@example.com"]);
  assert.equal(box.querySelector(".set-saved").textContent, "Saved");
  await write(1, "ana@example.com");
  assert.equal(sent.length, 3);
  pane.destroy();
});

test("a refused value goes back to the one before", async () => {
  const { box, pane, open, fields, write } = await opened();
  open();
  await write(1, "nowhere");
  assert.equal(fields()[1].value, hers.email);
  assert.equal(box.querySelector(".set-saved").textContent, "");
  pane.destroy();
});

test("a refusal that arrives late never takes what is being written in the same field", async () => {
  let refuse;
  const { pane, open, fields } = await opened(() => new Promise((done) => (refuse = () => done(null))));
  open();
  const [, email] = fields();
  email.value = "nowhere";
  email.dispatchEvent(new Event("change"));
  await settled();
  email.focus();
  email.value = "nowhere@exam";
  refuse();
  await settled();
  assert.equal(email.value, "nowhere@exam");
  pane.destroy();
});

test("going back to the first value while a save is on its way is saved too", async () => {
  const answers = [];
  const { pane, sent, open, fields, write } = await opened((given) => new Promise((done) => answers.push(() => done({ ...connected, author: given }))));
  open();
  await write(0, "Bia");
  await write(0, "Ana");
  answers.shift()();
  await settled();
  assert.equal(fields()[0].value, "Ana");
  answers.shift()();
  await settled();
  assert.deepEqual(sent.map(([, , given]) => given.name), ["Bia", "Ana"]);
  assert.equal(fields()[0].value, "Ana");
  assert.equal(fields()[0].getAttribute("aria-busy"), null);
  pane.destroy();
});

test("when the way back is refused the field shows what the server kept", async () => {
  const answers = [];
  const { pane, open, fields, write } = await opened((given) => new Promise((done) => answers.push((kept) => done(kept ? { ...connected, author: given } : null))));
  open();
  await write(0, "Bia");
  await write(0, "Ana");
  answers.shift()(true);
  await settled();
  answers.shift()(false);
  await settled();
  assert.equal(fields()[0].value, "Bia");
  pane.destroy();
});

test("two fields left one after the other never undo each other", async () => {
  const answers = [];
  const { pane, sent, open, fields } = await opened((given) => new Promise((done) => answers.push(() => done({ ...connected, author: given }))));
  open();
  const [name, email] = fields();
  name.value = "Ana Lima";
  name.dispatchEvent(new Event("change"));
  email.value = "ana@example.com";
  email.dispatchEvent(new Event("change"));
  await settled();
  assert.equal(sent.length, 1);
  answers.shift()();
  await settled();
  answers.shift()();
  await settled();
  assert.deepEqual(sent[1][2], { name: "Ana Lima", email: "ana@example.com" });
  assert.deepEqual([name.value, email.value], ["Ana Lima", "ana@example.com"]);
  pane.destroy();
});

test("a list that changes while the person writes keeps the field where it is", async () => {
  const { box, pane, open, fields, repaint } = await opened();
  open();
  const [name] = fields();
  const row = box.querySelector(".set-item");
  name.focus();
  name.value = "Ana Li";
  repaint();
  assert.equal(box.querySelector(".set-item"), row);
  assert.equal(name.value, "Ana Li");
  document.activeElement = body;
  repaint();
  assert.notEqual(box.querySelector(".set-item"), row);
  assert.equal(fields()[0], name);
  pane.destroy();
});
