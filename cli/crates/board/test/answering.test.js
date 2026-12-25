import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const heard = [];
const late = [];
const asked = [];
Object.assign(globalThis.document, { documentElement: element("html"), addEventListener: (name, listener) => name === "keydown" && heard.push(listener), removeEventListener() {}, getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] });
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
globalThis.fetch = (path, options = {}) => {
  if (!options.method || options.method === "GET") return Promise.resolve({ ok: false, status: 503, json: async () => ({}) });
  asked.push(JSON.parse(options.body));
  return new Promise((resolve) => late.push(resolve));
};
registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { createAnswering } = await import("../page/answering.js");
const { state } = await import("../page/app.js");

const settled = () => new Promise((done) => setImmediate(done));
const reply = async (status, given) => {
  late.shift()({ ok: status === 200, status, json: async () => given, text: async () => JSON.stringify(given) });
  await settled();
};

const question = (questions) => ({ kind: "ask", ask: "question", status: "pending", asked: 1, questions });
const single = () => question([{ header: "Rounding", text: "Round where?", choices: [{ label: "Total" }, { label: "Each" }] }]);
const multi = () => question([{ header: "Where", text: "Where?", multi: true, choices: [{ label: "Board" }, { label: "Terminal" }] }]);

function shown(ask) {
  asked.length = late.length = 0;
  state.may = { drive: true, approve: true };
  const card = { id: "a", items: [ask] };
  const view = {};
  const root = element("main");
  body.replaceChildren();
  body.append(root);
  const paint = () => {
    root.replaceChildren();
    const held = answers.waiting(card);
    if (held) root.append(held.body);
  };
  const answers = createAnswering({ id: "a", view, current: () => card, root: () => "/w", update: paint, paint });
  paint();
  const options = () => root.querySelectorAll(".askq-opt");
  const press = (key) => heard.forEach((listener) => listener({ key, target: body, preventDefault() {} }));
  return { card, view, root, answers, options, press };
}

test("a clicked option shows as sending before the server answers, and nothing else is sent", async () => {
  const { card, root, answers, options, press } = shown(single());
  options()[0].click();
  assert.equal(root.querySelector(".askq").getAttribute("aria-busy"), "true");
  assert.match(options()[0].textContent, /Sending…/);
  assert.ok(options()[0].className.includes("on"));
  assert.ok(options().every((each) => each.tagName === "LABEL" || each.hasAttribute("disabled")));
  options()[1].click();
  press("2");
  answers.dismiss(1);
  assert.deepEqual(asked, [{ asked: 1, answers: [["Total"]] }]);
  await reply(200, { id: "a", items: [] });
  assert.deepEqual(card.items, []);
  assert.equal(root.querySelector(".askq"), null);
});

test("an answer the server refused gives the question back with what was chosen and typed", async () => {
  const { view, root, options } = shown(multi());
  options()[1].click();
  view.questions[1].others[0] = "Phone";
  root.querySelector(".btn").click();
  assert.match(root.querySelector(".btn").textContent, /Sending…/);
  assert.equal(root.querySelector(".askq-input").value ?? root.querySelector(".askq-input").getAttribute("value"), "Phone");
  await reply(500, { error: "down" });
  assert.equal(root.querySelector(".askq").getAttribute("aria-busy"), null);
  assert.doesNotMatch(root.querySelector(".btn").textContent, /Sending…/);
  assert.ok(options()[1].className.includes("on"));
  assert.equal(view.questions[1].others[0], "Phone");
  root.querySelector(".btn").click();
  assert.deepEqual(asked.at(-1), { asked: 1, answers: [["Terminal", "Phone"]] });
  await reply(200, { id: "a", items: [] });
});

test("dismissing locks the card without marking an option, and only once", async () => {
  const { root, answers, options } = shown(single());
  answers.dismiss(1);
  answers.dismiss(1);
  assert.deepEqual(asked, [{ asked: 1, dismiss: true }]);
  assert.equal(root.querySelector(".askq").getAttribute("aria-busy"), "true");
  assert.ok(options().every((each) => !each.className.split(" ").includes("on")));
  await reply(200, { id: "a", items: [] });
});

test("a permission is still sent once while it is on its way", async () => {
  const { card, view, answers } = shown({ kind: "ask", ask: "permission", status: "pending", asked: 2, tool: "Bash", input: { command: "ls" } });
  const menu = answers.menuOf(card);
  answers.choose(menu, "no");
  answers.choose(menu, "no");
  assert.deepEqual(asked, [{ asked: 2, choice: "no" }]);
  assert.deepEqual(view.sending, { key: "ask-2", id: "no" });
  await reply(200, { id: "a", items: [] });
  assert.equal(view.sending, null);
});
