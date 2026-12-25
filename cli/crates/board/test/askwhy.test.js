import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { test } from "node:test";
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
globalThis.fetch = () => Promise.resolve({ ok: false, status: 503, json: async () => ({}) });
registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { detailOf } = await import("../page/inboxitem.js");
const { permissionInline } = await import("../page/asking.js");
const { state } = await import("../page/app.js");

const WARNING = "the sensitive guardrail asks: a credential (ghp_…) would be written";
const ask = (more = {}) => ({ kind: "ask", ask: "permission", status: "pending", asked: 1, tool: "Bash", input: { command: "cp a b", description: "Copy the settings" }, reason: WARNING, always: null, ...more });
const inbox = (asked) => {
  const root = element("div");
  const parts = detailOf({ kind: "permission", ask: asked, card: { id: "c", title: "T", items: [] } }, { settle() {}, repaint() {}, snooze() {} });
  root.append(...parts.filter(Boolean));
  return root;
};
const task = (asked) => permissionInline(asked, "/w", { choose() {} });

for (const [where, draw] of [["the Inbox", inbox], ["a task", task]]) {
  test(`${where} shows the warning of a permission as text before Accept, and its description`, () => {
    const said = draw(ask()).textContent;
    assert.ok(said.includes(WARNING), said);
    assert.ok(said.indexOf(WARNING) < said.indexOf("Accept"));
    assert.ok(said.indexOf("Copy the settings") < said.indexOf("Accept"));
    const plain = draw(ask({ reason: null, input: { command: "cp a b" } }));
    assert.equal(plain.querySelector(".ask-reason"), null);
    assert.equal(plain.querySelector(".ask-about"), null);
  });

  test(`${where} keeps the whole words of a guardrail behind copy`, () => {
    const short = draw(ask({ reason: "It writes in .git, inside a git folder", whole: WARNING })).querySelector(".ask-reason");
    assert.equal(short.textContent, "It writes in .git, inside a git folder");
    assert.ok(short.querySelector(".copy"));
    assert.equal(draw(ask()).querySelector(".ask-reason").querySelector(".copy"), null);
  });

  test(`${where} shows the whole of a long warning in a box of bounded height, with any markup as text`, () => {
    const shown = draw(ask({ reason: `<b>${"x".repeat(9000)}`, tool: "WebFetch" }));
    const text = shown.querySelector(".ask-reason").textContent;
    assert.equal(text, `<b>${"x".repeat(9000)}`);
  });
}

test("the Inbox offers the rule of its own person after the answers", () => {
  Object.assign(state, { me: { id: "ana" }, may: { drive: true, approve: true, manage: true }, projects: [{ id: "p", name: "Payments" }] });
  const trusted = { action: "npm test", by: [{ id: "ana", times: 5 }] };
  const said = inbox(ask({ reason: null, always: "Bash(npm test)", input: { command: "npm test" }, trusted })).textContent;
  assert.ok(said.indexOf("You accepted npm test 5 times") > said.indexOf("Open task"));
  assert.ok(said.endsWith("Always accept"));
});

test("the box of a warning and of a description wraps and scrolls instead of growing", () => {
  const sheet = readFileSync(new URL("../page/timeline.css", import.meta.url), "utf8");
  const rule = sheet.match(/\.ask-about, \.ask-reason p \{([^}]*)\}/)[1];
  assert.match(rule, /max-height: \d+px/);
  assert.match(rule, /overflow: auto/);
  assert.match(rule, /overflow-wrap: anywhere/);
});
