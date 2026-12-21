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

const { hidden, parse } = await import("../page/patch.js");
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

test("the unchanged lines git leaves out are counted before each hunk", () => {
  const [file, added] = parse(TWO);
  assert.deepEqual(hidden(file), [2, 14]);
  assert.deepEqual(hidden(added), [0]);
  assert.deepEqual(hidden(parse("diff --git a/a b/a\n@@ -4,0 +5,1 @@\n+x\n")[0]), [4]);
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
});

test("binary and very large files get one line instead of their lines", () => {
  const [picture] = parse("diff --git a/a.png b/a.png\nindex 1..2 100644\nBinary files a/a.png and b/a.png differ\n");
  assert.equal(stateOf(picture), "Binary file");
  assert.equal(fileBody(picture).textContent, "Binary file");
  const lines = Array.from({ length: 3001 }, (_, at) => `+${at}`).join("\n");
  const [large] = parse(`diff --git a/big.txt b/big.txt\n@@ -0,0 +1,3001 @@\n${lines}\n`);
  assert.equal(stateOf(large), "Too large to show here");
});

test("a diff shows a quiet divider with the count where lines were left out, and a true minus sign", () => {
  const [file] = parse(TWO);
  const body = fileBody(file);
  const gaps = body.having("cgap");
  assert.deepEqual(
    gaps.map((gap) => gap.having("cgap-n")[0].textContent),
    ["2 unchanged lines", "14 unchanged lines"],
  );
  assert.equal(gaps[0].getAttribute("role"), "separator");
  assert.equal(gaps[0].tagName, "DIV");
  const removed = body.having("del")[0];
  assert.equal(removed.having("s")[0].textContent, "−");
  assert.equal(removed.having("n")[0].textContent, "4");
});

test("the column lists each file with its name, folder and figures, and opens one diff at a time under its row", () => {
  const column = createChanges({ refresh() {} });
  document.body.replaceChildren(column.element);
  column.update({ diff: TWO });
  const rows = column.element.having("cfile");
  assert.equal(rows.length, 2);
  assert.equal(rows[0].having("name")[0].textContent, "signature.rs");
  assert.equal(rows[0].having("cfile-folder")[0].textContent, "src/pay");
  assert.deepEqual([rows[0].having("d-add")[0].textContent, rows[0].having("d-del")[0].textContent], ["+2", "−1"]);
  assert.deepEqual([rows[1].having("d-add")[0].textContent, rows[1].having("d-del")[0].textContent], ["+2", ""]);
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
  const column = createChanges({ refresh: () => asked++ });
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
  column.element.having("quiet")[0].click();
  assert.equal(asked, 2);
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
