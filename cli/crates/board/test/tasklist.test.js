import assert from "node:assert/strict";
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
globalThis.fetch = async () => ({ ok: false, status: 503, json: async () => ({}) });

registerHooks({
  resolve: (name, context, next) => next(name.startsWith("/own/") ? new URL(`../../web/page/${name.slice(5)}`, import.meta.url).href : name, context),
});

const { state } = await import("../page/app.js");
const { createTaskList } = await import("../page/tasklist.js");

const drafts = [
  { id: "one", key: "PAY-1", title: "Refund flow", source: "jira", column: "backlog" },
  { id: "two", title: "Local fix", source: "local", column: "backlog" },
];
const review = { id: "three", title: "Empty cart", source: "local", column: "review" };

function listed(cards) {
  const gone = [];
  const tasks = createTaskList((view) => gone.push(view));
  const show = (next) => {
    state.cards = next;
    tasks.update();
  };
  show(cards);
  return { root: tasks.element, rows: tasks.element.querySelector(".side-rows"), gone, show };
}

const titles = (root) => root.querySelectorAll(".name").map((each) => each.textContent);

function tags(root) {
  return root.children.flatMap((each) => [each.tagName, ...tags(each)]);
}

test("without tasks the sidebar's list shows nothing", () => {
  const { root, rows } = listed([]);
  assert.equal(rows.children.length, 0);
  assert.equal(root.textContent, "");
});

test("the sidebar lists the tasks in their groups without a search field, and a click opens one", () => {
  const { root, rows, gone } = listed([...drafts, review]);
  assert.deepEqual(rows.children.map((each) => each.getAttribute("aria-label")), ["In review", "Drafts"]);
  assert.deepEqual(titles(root), ["Empty cart", "Refund flow", "Local fix"]);
  assert.ok(!tags(root).includes("INPUT"));
  root.querySelectorAll(".side-row")[1].click();
  assert.deepEqual(gone, [{ name: "card", id: "one" }]);
});

test("the sidebar's list is empty again once the last task leaves", () => {
  const { root, rows, show } = listed(drafts);
  assert.equal(rows.children.length, 1);
  show([]);
  assert.equal(rows.children.length, 0);
  assert.equal(root.textContent, "");
});
