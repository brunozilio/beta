import assert from "node:assert/strict";
import { test } from "node:test";
import { alike, createKept, place } from "../page/kept.js";
import { fakeDom, element } from "./fakedom.js";

fakeDom();

function parentOf(...nodes) {
  const parent = { children: [...nodes], moves: 0 };
  Object.defineProperty(parent, "firstChild", { get: () => parent.children[0] || null });
  const adopt = (node) => {
    node.remove = () => (parent.children = parent.children.filter((each) => each !== node));
    Object.defineProperty(node, "nextSibling", { configurable: true, get: () => parent.children[parent.children.indexOf(node) + 1] || null });
  };
  parent.children.forEach(adopt);
  parent.insertBefore = (node, before) => {
    parent.moves += 1;
    parent.children = parent.children.filter((each) => each !== node);
    parent.children.splice(before ? parent.children.indexOf(before) : parent.children.length, 0, node);
    adopt(node);
  };
  return parent;
}

const row = (key) => ({ dataset: { item: key } });

test("items read again with the same words are the ones already known", () => {
  assert.ok(alike({ a: [1, { b: "x" }] }, { a: [1, { b: "x" }] }));
  for (const other of [{ a: [1] }, { a: [1, { b: "y" }] }, { a: { 0: 1, 1: { b: "x" } } }, null]) assert.ok(!alike({ a: [1, { b: "x" }] }, other));
  const kept = createKept();
  const items = [{ id: "1", text: "a" }, { id: "2", text: "b" }];
  const first = kept.shared(items);
  assert.equal(kept.shared(structuredClone(items)), first);
  const next = kept.shared([{ id: "1", text: "a" }, { id: "2", text: "c" }, { id: "3", text: "" }]);
  assert.equal(next[0], first[0]);
  assert.notEqual(next[1], first[1]);
});

test("a row is built again only when what it reads changed, and keeps its element", () => {
  const kept = createKept();
  const ctx = { expanded: new Set() };
  let built = 0;
  const draw = (deps, more = {}) => {
    const node = kept.row(Object.assign(ctx, more), "a", deps, (view) => {
      built += 1;
      const made = element("div");
      made.className = view.expanded.has("a:show") ? "tl-step open" : "tl-step enter";
      return made;
    });
    kept.finish();
    return node;
  };
  const node = draw(["x"]);
  node.classList.add("joined");
  assert.equal(draw(["x"]), node);
  ctx.expanded.add("other");
  draw(["x"]);
  assert.equal(built, 1);
  ctx.expanded.add("a:show");
  assert.equal(draw(["x"]), node);
  assert.deepEqual([built, node.className], [2, "tl-step open joined"]);
  assert.equal(draw(["y"], { grips: () => true }), node);
  assert.equal(built, 2);
  assert.equal(draw(["y"], { grips: () => false }), node);
  assert.equal(built, 3);
});

test("placing touches only the rows that came or went, and leaves alone the one a person holds", () => {
  const [a, b, c, d] = ["a", "b", "c", "d"].map(row);
  const parent = parentOf(a, b, c);
  assert.equal(place(parent, [a, c, d]), false);
  assert.deepEqual(parent.children, [a, c, d]);
  assert.equal(parent.moves, 1);
  const fresh = row("c");
  assert.equal(place(parent, [a, fresh, d], (node) => node === c), true);
  assert.deepEqual(parent.children, [a, c, d]);
  assert.equal(place(parent, [a, fresh, d]), false);
  assert.deepEqual(parent.children, [a, fresh, d]);
});
