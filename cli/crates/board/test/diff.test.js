import assert from "node:assert/strict";
import { test } from "node:test";

class Node {
  constructor() {
    this.parentNode = null;
    this.childNodes = [];
  }
  get textContent() {
    return this.childNodes.map((child) => child.textContent).join("");
  }
}

class Text extends Node {
  constructor(text) {
    super();
    this.text = text;
  }
  get textContent() {
    return this.text;
  }
}

class Element extends Node {
  constructor(tag) {
    super();
    this.tagName = tag.toUpperCase();
    this.attributes = {};
    this.listeners = {};
    this.style = { setProperty: (name, value) => (this.style[name] = value), removeProperty: (name) => delete this.style[name] };
    this.classes = new Set();
    this.classList = {
      add: (...names) => names.forEach((name) => this.classes.add(name)),
      remove: (...names) => names.forEach((name) => this.classes.delete(name)),
      contains: (name) => this.classes.has(name),
      toggle: (name, on = !this.classes.has(name)) => (on ? this.classes.add(name) : this.classes.delete(name), on),
    };
  }
  get className() {
    return [...this.classes].join(" ");
  }
  set className(names) {
    this.classes = new Set(String(names).split(" ").filter(Boolean));
  }
  get children() {
    return this.childNodes.filter((child) => child instanceof Element);
  }
  get firstElementChild() {
    return this.children[0] ?? null;
  }
  get lastElementChild() {
    return this.children.at(-1) ?? null;
  }
  get isConnected() {
    let node = this;
    while (node.parentNode) node = node.parentNode;
    return node === document.body;
  }
  set innerHTML(html) {
    this.childNodes = [];
    this.append(new Text(html.replace(/<[^>]+>/g, "")));
  }
  setAttribute(name, value) {
    this.attributes[name] = String(value);
  }
  getAttribute(name) {
    return this.attributes[name] ?? null;
  }
  append(...nodes) {
    for (const node of nodes) {
      node.parentNode?.childNodes.splice(node.parentNode.childNodes.indexOf(node), 1);
      node.parentNode = this;
      this.childNodes.push(node);
    }
  }
  replaceChildren(...nodes) {
    for (const child of this.childNodes) child.parentNode = null;
    this.childNodes = [];
    this.append(...nodes);
  }
  replaceWith(node) {
    const parent = this.parentNode;
    const at = parent.childNodes.indexOf(this);
    node.remove();
    parent.childNodes[at] = node;
    node.parentNode = parent;
    this.parentNode = null;
  }
  matches(selector) {
    return selector === ":hover" && Boolean(this.hovered);
  }
  getBoundingClientRect() {
    return { top: this.parentNode ? this.parentNode.childNodes.indexOf(this) * 28 : 0 };
  }
  remove() {
    this.parentNode?.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1);
    this.parentNode = null;
  }
  contains(node) {
    for (let at = node; at; at = at.parentNode) if (at === this) return true;
    return false;
  }
  addEventListener(name, listener) {
    (this.listeners[name] ||= []).push(listener);
  }
  removeEventListener(name, listener) {
    this.listeners[name] = (this.listeners[name] || []).filter((each) => each !== listener);
  }
  dispatchEvent(event) {
    for (const listener of this.listeners[event.type] || []) listener(event);
  }
  click() {
    this.dispatchEvent({ type: "click", target: this, stopPropagation() {}, preventDefault() {} });
  }
  focus() {
    document.activeElement = this;
  }
  scrollIntoView() {}
  all(test, found = []) {
    for (const child of this.children) {
      if (test(child)) found.push(child);
      child.all(test, found);
    }
    return found;
  }
  having(name) {
    return this.all((each) => each.classes.has(name));
  }
}

const listeners = {};
globalThis.document = {
  body: new Element("body"),
  activeElement: null,
  createElement: (tag) => new Element(tag),
  createTextNode: (text) => new Text(text),
  addEventListener: (name, listener) => (listeners[name] = [...(listeners[name] || []).filter((each) => each !== listener), listener]),
  removeEventListener: (name, listener) => (listeners[name] = (listeners[name] || []).filter((each) => each !== listener)),
};
globalThis.Node = Node;
globalThis.window = { matchMedia: () => ({ matches: true }), addEventListener() {}, dispatchEvent() {} };
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };

const { gapsOf, parse } = await import("../page/patch.js");
const { createChanges, fileBody, said, stateOf } = await import("../page/changes.js");

const press = (key, target = document.body) => {
  const event = { key, target, defaultPrevented: false, preventDefault() {
    this.defaultPrevented = true;
  } };
  for (const listener of listeners.keydown || []) listener(event);
  return event;
};

const TWO = [
  "diff --git a/src/pay/signature.rs b/src/pay/signature.rs",
  "index 1..2 100644",
  "--- a/src/pay/signature.rs",
  "+++ b/src/pay/signature.rs",
  "@@ -3,3 +3,3 @@ fn verify()",
  " keep",
  "+new",
  "-old",
  " tail",
  "@@ -20,2 +20,3 @@ fn other()",
  " a",
  "+b",
  " c",
  "diff --git a/notes.md b/notes.md",
  "new file mode 100644",
  "--- /dev/null",
  "+++ b/notes.md",
  "@@ -0,0 +1,2 @@",
  "+one",
  "+two",
  "",
].join("\n");

test("a file's removed lines come before the lines that replace them, with their own numbers", () => {
  const [file] = parse(TWO);
  assert.deepEqual(
    file.hunks[0].lines.map((line) => [line.kind, line.old, line.new, line.text]),
    [
      ["ctx", 3, 3, "keep"],
      ["del", 4, "", "old"],
      ["add", "", 4, "new"],
      ["ctx", 5, 5, "tail"],
    ],
  );
  assert.equal(file.status, "modified");
  assert.deepEqual([file.added, file.removed], [2, 1]);
});

test("the unchanged lines git leaves out are placed before each hunk and after the last, by the new file's numbers", () => {
  const [file, added] = parse(TWO);
  assert.deepEqual(gapsOf(file), [
    { from: 1, to: 2 },
    { from: 6, to: 19 },
    { from: 23, to: null },
  ]);
  assert.deepEqual(gapsOf(added), [
    { from: 1, to: 0 },
    { from: 3, to: null },
  ]);
  assert.deepEqual(gapsOf(parse("diff --git a/a b/a\n@@ -4,0 +5,1 @@\n+x\n")[0]), [
    { from: 1, to: 4 },
    { from: 6, to: null },
  ]);
  assert.deepEqual(gapsOf(parse("diff --git a/a b/a\n@@ -10,4 +10,2 @@\n a\n-b\n-c\n d\n@@ -40,1 +38,1 @@\n-e\n+f\n")[0]), [
    { from: 1, to: 9 },
    { from: 12, to: 37 },
    { from: 39, to: null },
  ]);
});

test("each file keeps its own patch to copy, and new, deleted and renamed files say so", () => {
  const [file, added] = parse(TWO);
  assert.ok(file.text.startsWith("diff --git a/src/pay/signature.rs"));
  assert.ok(!file.text.includes("notes.md"));
  assert.equal(added.status, "added");
  const [moved] = parse("diff --git a/old/x.rs b/new/x.rs\nsimilarity index 100%\nrename from old/x.rs\nrename to new/x.rs\n");
  assert.equal(moved.status, "renamed");
  assert.equal(moved.from, "old/x.rs");
  assert.equal(said(moved), "old/x.rs → new/x.rs · renamed");
  assert.equal(stateOf(moved), "No changes to the content");
  const [gone] = parse("diff --git a/x b/x\ndeleted file mode 100644\n@@ -1,1 +0,0 @@\n-x\n");
  assert.equal(gone.status, "deleted");
  const [torn, left] = parse("diff --git a/x b/x\nunmerged\n@@ -1,1 +1,2 @@\n x\n+y\ndiff --git a/z b/z\nunmerged\n");
  assert.deepEqual([torn.conflict, torn.added, said(torn), stateOf(torn)], [true, 1, "x · modified · Conflict", ""]);
  assert.deepEqual([left.conflict, stateOf(left), gone.conflict], [true, "Conflict", false]);
});

test("binary and very large files get one line instead of their lines", () => {
  const [picture] = parse("diff --git a/a.png b/a.png\nindex 1..2 100644\nBinary files a/a.png and b/a.png differ\n");
  assert.equal(stateOf(picture), "Binary file");
  assert.equal(fileBody(picture).textContent, "Binary file");
  const lines = Array.from({ length: 3001 }, (_, at) => `+${at}`).join("\n");
  const [large] = parse(`diff --git a/big.txt b/big.txt\n@@ -0,0 +1,3001 @@\n${lines}\n`);
  assert.equal(stateOf(large), "Too large to show here");
});

test("a diff without a source of lines shows only its hunks, with a true minus sign", () => {
  const [file] = parse(TWO);
  const body = fileBody(file);
  assert.equal(body.having("cgap").length, 0);
  const removed = body.having("del")[0];
  assert.equal(removed.having("s")[0].textContent, "−");
  assert.equal(removed.having("n")[0].textContent, "4");
});

test("the column lists each file with its name and a bar of its size, and opens one diff at a time under its row", () => {
  const column = createChanges({ refresh() {} });
  document.body.replaceChildren(column.element);
  column.update({ diff: TWO });
  const rows = column.element.having("cfile");
  assert.equal(rows.length, 2);
  assert.equal(rows[0].having("name")[0].textContent, "signature.rs");
  const said = ["src/pay/signature.rs · modified · +2 −1", "notes.md · added · +2"];
  assert.deepEqual(rows.map((row) => row.getAttribute("aria-label")), said);
  assert.deepEqual(rows.map((row) => row.attributes["data-tip"] ?? row.dataset?.tip), said);
  assert.deepEqual(rows.map((row) => row.having("cfile-kind").length), [0, 1]);
  const bars = rows.map((row) => row.having("cfile-bar")[0].children.map((part) => [part.className, Math.round(Number.parseFloat(part.style.width))]));
  assert.deepEqual(bars, [[["grew", 67], ["shrank", 33]], [["grew", 67]]]);
  rows[0].click();
  assert.equal(rows[0].getAttribute("aria-expanded"), "true");
  assert.equal(rows[0].parentNode.having("cviewer").length, 1);
  rows[1].click();
  assert.equal(rows[0].getAttribute("aria-expanded"), "false");
  assert.equal(column.element.having("cviewer").length, 1);
  assert.equal(rows[1].parentNode.having("cviewer").length, 1);
  rows[1].click();
  assert.equal(column.element.having("cviewer").length, 0);
});

test("arrows move the open diff between files and escape closes it, but not while typing", () => {
  const column = createChanges({});
  document.body.replaceChildren(column.element);
  column.update({ diff: TWO });
  const rows = column.element.having("cfile");
  rows[0].click();
  press("ArrowDown");
  assert.equal(rows[1].getAttribute("aria-expanded"), "true");
  press("ArrowDown");
  assert.equal(rows[0].getAttribute("aria-expanded"), "true");
  const field = new Element("textarea");
  field.closest = () => field;
  press("Escape", field);
  assert.equal(rows[0].getAttribute("aria-expanded"), "true");
  press("Escape");
  assert.equal(column.element.having("cviewer").length, 0);
  assert.equal(document.activeElement, rows[0]);
  assert.equal(press("ArrowDown").defaultPrevented, false);
});

test("the column keeps the open file across updates and says when it loads, fails or has nothing", () => {
  let asked = 0;
  let reviewed = 0;
  const column = createChanges({ refresh: () => asked++, review: () => reviewed++ });
  document.body.replaceChildren(column.element);
  column.update({ diff: null });
  assert.ok(column.element.textContent.includes("Loading…"));
  column.update({ diff: "", error: "boom" });
  assert.ok(column.element.textContent.includes("Couldn't load the changes"));
  column.element.having("link")[0].click();
  assert.equal(asked, 1);
  column.update({ diff: "" });
  assert.ok(column.element.textContent.includes("No changes yet"));
  column.update({ diff: TWO });
  column.element.having("cfile")[1].click();
  column.update({ diff: `${TWO}\n` });
  assert.equal(column.element.having("cfile")[1].getAttribute("aria-expanded"), "true");
  const review = column.element.having("changes-review")[0];
  assert.equal(review.hidden, true);
  column.update({ diff: TWO, reviewable: true });
  assert.equal(review.hidden, false);
  assert.equal(review.textContent, "ReviewR");
  review.click();
  assert.deepEqual([asked, reviewed], [1, 1]);
  assert.equal(column.element.having("quiet").length, 0);
});

test("a file named from the timeline opens under its row, and a file the diff lacks opens nothing", () => {
  const column = createChanges({});
  document.body.replaceChildren(column.element);
  column.update({ diff: TWO });
  column.show("notes.md");
  const rows = column.element.having("cfile");
  assert.equal(rows[1].getAttribute("aria-expanded"), "true");
  column.show("missing.rs");
  assert.equal(rows[1].getAttribute("aria-expanded"), "true");
  column.destroy();
});

const WIDE = [
  "diff --git a/src/long.rs b/src/long.rs",
  "--- a/src/long.rs",
  "+++ b/src/long.rs",
  "@@ -3,1 +3,1 @@ fn top()",
  "-old",
  "+new",
  "@@ -60,1 +60,2 @@ fn far()",
  " kept",
  "+more",
  "",
].join("\n");

function source(total) {
  const asked = [];
  const load = (path, from, count) => {
    asked.push([path, from, count]);
    const lines = Array.from({ length: Math.max(0, Math.min(count, total - from + 1)) }, (_, at) => `line ${from + at}`);
    return Promise.resolve({ lines, total });
  };
  return { asked, load };
}

const settle = () => new Promise((done) => setImmediate(done));
const numbers = (holder) => holder.having("keep").map((row) => Number(row.having("n")[0].textContent));

test("with a source of lines a divider becomes an expander that reveals twenty lines up or down and all when few are left", async () => {
  const { asked, load } = source(70);
  const body = fileBody(parse(WIDE)[0], load);
  await settle();
  const [first, middle, last] = body.having("cgap-zone");
  assert.equal(first.having("cgap")[0].tagName, "BUTTON");
  assert.equal(first.having("cgap-n")[0].textContent, "2 unchanged lines");
  first.having("cgap")[0].click();
  await settle();
  assert.deepEqual(numbers(first), [1, 2]);
  assert.equal(first.having("cgap").length, 0);
  assert.equal(middle.having("cgap-n")[0].textContent, "56 unchanged lines");
  const ways = () => middle.having("cgap-go").map((button) => button.getAttribute("data-way"));
  assert.deepEqual(ways(), ["down", "up"]);
  middle.having("cgap-go")[0].click();
  await settle();
  assert.deepEqual(numbers(middle).slice(0, 2), [4, 5]);
  assert.equal(middle.having("cgap-n")[0].textContent, "36 unchanged lines");
  middle.having("cgap-go")[1].click();
  await settle();
  assert.deepEqual(numbers(middle).slice(-2), [58, 59]);
  assert.equal(middle.having("cgap-n")[0].textContent, "16 unchanged lines");
  middle.having("cgap")[0].click();
  await settle();
  assert.deepEqual(numbers(middle), Array.from({ length: 56 }, (_, at) => at + 4));
  assert.equal(last.having("cgap-n")[0].textContent, "9 unchanged lines");
  assert.deepEqual(asked, [
    ["src/long.rs", 62, 0],
    ["src/long.rs", 1, 2],
    ["src/long.rs", 4, 20],
    ["src/long.rs", 40, 20],
    ["src/long.rs", 24, 16],
  ]);
});

test("the expander after the last hunk shows only once the file is longer, and a failed load says so", async () => {
  const short = source(61);
  const body = fileBody(parse(WIDE)[0], short.load);
  await settle();
  assert.equal(body.having("cgap-zone")[2].having("cgap").length, 0);
  const added = source(2);
  const fresh = fileBody(parse(TWO)[1], added.load);
  await settle();
  assert.equal(fresh.having("cgap-zone").length, 0);
  assert.deepEqual(added.asked, []);
  const broken = fileBody(parse(WIDE)[0], () => Promise.reject(new Error("gone")));
  await settle();
  broken.having("cgap")[0].click();
  await settle();
  assert.equal(broken.having("cgap-n")[0].textContent, "Couldn't load these lines");
  assert.equal(broken.having("cgap")[0].tagName, "BUTTON");
});

test("files of the same name are told apart by their folder", () => {
  const file = (name) => `diff --git a/${name} b/${name}\n--- a/${name}\n+++ b/${name}\n@@ -1,1 +1,1 @@\n-old\n+new\n`;
  const column = createChanges({});
  document.body.replaceChildren(column.element);
  column.update({ diff: file("w/french/src/board.tsv") + file("w/german/src/board.tsv") + file("w/a.js") });
  assert.deepEqual(column.element.having("name").map((each) => each.textContent), ["a.js", "french/src/board.tsv", "german/src/board.tsv"]);
  column.destroy();
});

test("what changes while the column is read keeps the rows of the files that did not", () => {
  const file = (name, line) => `diff --git a/${name} b/${name}\n--- a/${name}\n+++ b/${name}\n@@ -1,1 +1,1 @@\n-old\n+${line}\n`;
  const column = createChanges({});
  document.body.replaceChildren(column.element);
  column.update({ diff: file("a.js", "1") + file("b.js", "1") });
  const [first, second] = column.element.having("cfile");
  first.click();
  column.update({ diff: file("0.js", "1") + file("a.js", "1") + file("b.js", "2") });
  const rows = column.element.having("cfile");
  assert.equal(rows.length, 3);
  assert.equal(rows[0], first);
  assert.notEqual(rows[1], second);
  assert.equal(rows[0].getAttribute("aria-expanded"), "true");
  assert.equal(column.element.having("cfold").length, 1);
  column.update({ diff: "" });
  assert.equal(column.element.having("cfile").length, 0);
  column.destroy();
});

test("the column hands its source of lines to the open file", async () => {
  const { asked, load } = source(70);
  const column = createChanges({ lines: load });
  document.body.replaceChildren(column.element);
  column.update({ diff: WIDE });
  column.element.having("cfile")[0].click();
  await settle();
  assert.equal(column.element.having("cgap-zone").length, 3);
  assert.deepEqual(asked, [["src/long.rs", 62, 0]]);
  column.destroy();
});

test("the biggest change comes first, and the order waits for who is on the list while the agent works", async () => {
  const file = (name, count) => `diff --git a/${name} b/${name}\n--- a/${name}\n+++ b/${name}\n@@ -0,0 +1,${count} @@\n${"+x\n".repeat(count)}`;
  const settled = () => new Promise((resolve) => setTimeout(resolve, 5));
  const column = createChanges({});
  document.body.replaceChildren(column.element);
  document.activeElement = null;
  const names = () => column.element.having("name").map((each) => each.textContent);
  column.update({ diff: file("a.js", 1) + file("b.js", 3), live: true });
  assert.deepEqual(names(), ["b.js", "a.js"]);
  const [list] = column.element.having("cfiles");
  list.hovered = true;
  const grown = file("a.js", 5) + file("b.js", 3) + file("c.js", 9);
  column.update({ diff: grown, live: true });
  assert.deepEqual(names(), ["b.js", "a.js", "c.js"]);
  const kept = list.children[0];
  list.hovered = false;
  list.dispatchEvent({ type: "pointerleave" });
  await settled();
  assert.deepEqual(names(), ["c.js", "a.js", "b.js"]);
  assert.equal(list.children[2], kept);
  assert.equal(kept.having("grew")[0].style.width, `${(3 / 9) * 100}%`);
  list.hovered = true;
  const more = grown.replace(file("b.js", 3), file("b.js", 12));
  column.update({ diff: more, live: true });
  assert.deepEqual(names(), ["c.js", "a.js", "b.js"]);
  column.update({ diff: more, live: false });
  assert.deepEqual(names(), ["b.js", "c.js", "a.js"]);
  column.element.having("cfile")[2].click();
  column.update({ diff: file("a.js", 20) + file("b.js", 12), live: false });
  assert.deepEqual(names(), ["b.js", "a.js"]);
  column.element.having("cfile")[1].click();
  list.hovered = false;
  document.activeElement = null;
  await settled();
  assert.deepEqual(names(), ["a.js", "b.js"]);
  column.destroy();
});
