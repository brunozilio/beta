import { readFileSync } from "node:fs";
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
  set textContent(text) {
    this.text = text;
  }
}

class Element extends Node {
  constructor(tag) {
    super();
    this.tagName = tag.toUpperCase();
    this.attributes = {};
    this.listeners = {};
    this.dataset = {};
    this.style = { setProperty: (name, value) => (this.style[name] = value) };
    this.classes = new Set();
    this.classList = {
      add: (...names) => names.forEach((name) => this.classes.add(name)),
      remove: (...names) => names.forEach((name) => this.classes.delete(name)),
      contains: (name) => this.classes.has(name),
      toggle: (name, on = !this.classes.has(name)) => (on ? this.classes.add(name) : this.classes.delete(name), on),
    };
    if (["INPUT", "TEXTAREA"].includes(this.tagName)) this.value = "";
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
  get firstChild() {
    return this.childNodes[0] ?? null;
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
    const svg = /^<svg/.test(html);
    const child = svg ? new Element("svg") : new Text(html.replace(/<[^>]+>/g, ""));
    if (svg) child.html = html;
    this.append(child);
  }
  get innerHTML() {
    return this.childNodes.map((child) => child.html ?? child.textContent).join("");
  }
  setAttribute(name, value) {
    this.attributes[name] = String(value);
    if (name.startsWith("data-")) this.dataset[name.slice(5).replace(/-(.)/g, (_, letter) => letter.toUpperCase())] = String(value);
  }
  getAttribute(name) {
    return this.attributes[name] ?? null;
  }
  removeAttribute(name) {
    delete this.attributes[name];
  }
  append(...nodes) {
    for (const node of nodes) {
      const child = node instanceof Node ? node : new Text(String(node));
      child.parentNode?.childNodes.splice(child.parentNode.childNodes.indexOf(child), 1);
      child.parentNode = this;
      this.childNodes.push(child);
    }
  }
  replaceChildren(...nodes) {
    this.childNodes = [];
    this.append(...nodes);
  }
  before(node) {
    node.parentNode = this.parentNode;
    this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 0, node);
  }
  replaceWith(node) {
    const siblings = this.parentNode.childNodes;
    node.parentNode = this.parentNode;
    siblings[siblings.indexOf(this)] = node;
    this.parentNode = null;
  }
  remove() {
    this.parentNode?.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1);
    this.parentNode = null;
  }
  addEventListener(name, listener) {
    (this.listeners[name] ||= []).push(listener);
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
  matches(selector) {
    return selector.split(",").some((one) => fits(this, one.trim()));
  }
  closest(selector) {
    let node = this;
    while (node instanceof Element) {
      if (node.matches(selector)) return node;
      node = node.parentNode;
    }
    return null;
  }
  querySelectorAll(selector) {
    const found = [];
    const walk = (node) =>
      node.children.forEach((child) => {
        if (child.matches(selector)) found.push(child);
        walk(child);
      });
    walk(this);
    return found;
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] ?? null;
  }
}

function fits(element, selector) {
  const [tag, ...classes] = selector.split(".");
  if (tag && !/^[a-z0-9]+$/.test(tag)) return false;
  return (!tag || element.tagName === tag.toUpperCase()) && classes.every((name) => element.classes.has(name));
}

const heard = {};
globalThis.Node = Node;
globalThis.document = {
  body: new Element("body"),
  activeElement: null,
  createElement: (tag) => new Element(tag),
  createElementNS: (_, tag) => new Element(tag),
  createTextNode: (text) => new Text(text),
  addEventListener: (name, listener) => (heard[name] ||= []).push(listener),
  querySelector: () => null,
  querySelectorAll: () => [],
};
const copied = [];
Object.defineProperty(globalThis, "navigator", { value: { clipboard: { writeText: async (text) => copied.push(text) } }, configurable: true });
globalThis.setInterval = () => 1;
globalThis.setTimeout = () => 1;
globalThis.clearTimeout = () => {};

const { timeline } = await import("../page/timeline.js");
const { allowedSaid, alwaysOf, answersOf, askedRow, permissionInline, permissionMenu, permissionShown, questionCard, questionKey } = await import("../page/asking.js");
const { copyButton, diffBlock, rowsOf } = await import("../page/diffblock.js");
const { createKept } = await import("../page/kept.js");
const { cut, flipKey, lastLine, leftOut, opened, outcome } = await import("../page/folding.js");

function context() {
  const toggles = [];
  const ctx = { root: "/repo", expanded: new Set(), toggle: (key) => (toggles.push(key), ctx.expanded.has(key) ? ctx.expanded.delete(key) : ctx.expanded.add(key)), toggles };
  return ctx;
}

const ITEMS = [
  { id: "u", kind: "user", text: "Fix the refund" },
  { id: "x", kind: "text", text: "Reading the handler first." },
  { id: "r", kind: "tool", name: "Read", status: "done", input: { file_path: "/repo/src/handler.rs" } },
  { id: "e", kind: "tool", name: "Edit", status: "done", input: { file_path: "/repo/src/handler.rs", old_string: "let a = 1;", new_string: "let a = 2;\nlet b = 3;" } },
  { id: "w", kind: "tool", name: "Write", status: "done", input: { file_path: "/repo/sql/0043.sql", content: "CREATE TABLE x;\n" } },
  { id: "b", kind: "tool", name: "Bash", status: "done", input: { command: "cargo test -p payments\necho done" }, output: "running 41 tests\ntest result: ok. 41 passed\n" },
  { id: "f", kind: "tool", name: "Bash", status: "failed", input: { command: "pnpm e2e" }, output: "RUN checkout\nrunner: timed out\n" },
  { id: "t", kind: "tool", name: "TodoWrite", status: "done", input: { todos: [{ content: "Read", status: "completed" }, { content: "Fix", status: "in_progress" }] } },
  { id: "g", kind: "tool", name: "Grep", status: "done", input: { pattern: "refund", path: "/repo/src" } },
  { id: "a", kind: "agent", status: "done", label: "explore", output: "Found **two** handlers." },
  { id: "p", kind: "ask", ask: "permission", status: "answered", tool: "Bash", input: { command: "pnpm db:migrate" }, answer: "Yes" },
  { id: "q", kind: "ask", ask: "question", status: "answered", questions: [{ header: "Rounding", text: "Round each?", choices: [{ label: "Only the total" }, { label: "Each" }] }], answer: "Rounding: Only the total" },
  { id: "n", kind: "note", text: "Started a new conversation" },
  { id: "o", kind: "error", text: "the provider refused" },
  { id: "z", kind: "result", text: "Done.", duration: 65000, cost: 0.5 },
];

const card = (items, more = {}) => ({ id: "c", title: "Refund", items, state: "idle", ...more });
const at = (nodes, id) => nodes.find((node) => node.dataset.item === `${id}:0`);

test("each kind of item draws its row in the timeline language", () => {
  const nodes = timeline(card(ITEMS), context());
  assert.ok(at(nodes, "u").classList.contains("bubble"));
  assert.ok(at(nodes, "x").matches("div.tl-step.tl-say"));
  const read = at(nodes, "r").querySelector(".tl-row");
  assert.equal(read.tagName, "DIV");
  assert.ok(read.classList.contains("quiet"));
  assert.match(read.textContent, /^Readhandler\.rs$/);
  const edited = at(nodes, "e").querySelector(".tl-row");
  assert.equal(edited.querySelector(".code").textContent, "handler.rs");
  assert.equal(edited.getAttribute("aria-label"), "Edited src/handler.rs +2 −1");
  assert.equal(edited.querySelector(".delta").textContent, "+2−1");
  assert.equal(at(nodes, "e").querySelector(".ed-card"), null);
  assert.equal(at(nodes, "w").querySelector(".delta").textContent, "+1");
  const ran = at(nodes, "b").querySelector(".tl-row");
  assert.equal(ran.querySelector(".tl-lead").textContent, "Ran");
  assert.equal(ran.querySelector(".code").textContent, "cargo test -p payments");
  assert.equal(ran.querySelector(".tl-side"), null);
  assert.equal(at(nodes, "f").querySelector(".tl-side"), null);
  assert.equal(at(nodes, "f").querySelector(".tl-why"), null);
  assert.equal(at(nodes, "t").querySelector(".tl-label").textContent, "Fix");
  assert.equal(at(nodes, "g").querySelector(".tl-dim").textContent, "src");
  assert.equal(at(nodes, "a").querySelector(".tl-name").textContent, "explore");
  assert.equal(at(nodes, "p").querySelector(".code").textContent, "Bash pnpm db:migrate");
  assert.equal(at(nodes, "q").querySelector(".tl-dim").textContent, "Rounding: Only the total");
  assert.ok(at(nodes, "n").querySelector(".tl-row.quiet.wraps"));
  assert.equal(at(nodes, "o").querySelector(".tl-error").textContent, "the provider refused");
  assert.ok(at(nodes, "z").querySelector(".copy"));
  assert.equal(at(nodes, "z").querySelector(".tl-tally"), null);
});

test("an interrupted turn ends in one quiet line with how long it took, and neither an empty answer nor what it used", () => {
  const cut = { id: "i", kind: "console", tone: "brief", about: "interrupted", text: "Interrompido · O que o agente deve fazer em vez disso?" };
  const used = { id: "y", kind: "console", tone: "print", text: "  6m 40s · 1.4m in · 25.3k out" };
  const ended = (text) => ({ id: "z", kind: "result", text, duration: 400000 });
  const said = { id: "x", kind: "text", text: "Reading the handler." };
  const drawn = (...items) => {
    const nodes = timeline(card([ITEMS[0], ...items]), context());
    return { nodes, ids: nodes.map((node) => node.dataset.item).slice(1), line: at(nodes, "i")?.textContent };
  };

  const empty = drawn(cut, used, ended(""));
  assert.deepEqual([empty.ids, empty.line], [["u:0", "i:0"], "Interrupted · 6m 40s"]);
  assert.ok(at(empty.nodes, "i").matches("p.tl-cut"));
  const begun = drawn(said, cut, used, ended("Reading the handler."));
  assert.deepEqual(begun.ids, ["u:0", "x:0", "i:0"]);
  assert.deepEqual(drawn(cut, ended("")).ids, ["u:0", "i:0"]);
  assert.equal(drawn(cut).line, "Interrupted");
  const unsaid = drawn(cut, used, ended("Half an answer"));
  assert.deepEqual(unsaid.ids, ["u:0", "i:0", "z:0"]);
  assert.equal(at(unsaid.nodes, "z").querySelector(".tl-tally"), null);
  const whole = drawn(said, used, ended("Reading the handler."));
  assert.deepEqual(whole.ids, ["u:0", "z:0"]);
  assert.equal(at(whole.nodes, "z").querySelector(".tl-tally").textContent, "6m 40s · 1.4m in · 25.3k out");
});

test("the timeline opens with the brief, and a task still in the backlog is its draft with Start planning on enter", () => {
  const ctx = context();
  const nodes = timeline(card(ITEMS, { description: "Refunds round **each** line." }), ctx);
  assert.equal(nodes[0].dataset.item, "brief");
  assert.equal(nodes[0].querySelector(".tl-lead").textContent, "Brief");
  nodes[0].querySelector(".tl-row").click();
  assert.deepEqual(ctx.toggles, ["brief:show"]);
  assert.equal(timeline(card(ITEMS, { description: "Refunds round **each** line." }), ctx)[0].querySelector(".fold").textContent, "Refunds round each line.");
  const started = [];
  const draft = timeline(card([], { column: "backlog", description: "Write the email" }), { ...context(), start: () => ({ run: () => started.push(1), disabled: false }) });
  assert.equal(draft.length, 1);
  assert.equal(draft[0].querySelector(".tl-lead").textContent, "Draft");
  assert.equal(draft[0].querySelector(".tl-doc").textContent, "Write the email");
  draft[0].querySelector(".btn.primary").click();
  assert.deepEqual(started, [1]);
  assert.equal(timeline(card([], { column: "backlog" }), context())[0].querySelector(".btn"), null);
});

test("a tool still running says its verb in the present and a finished one in the past", () => {
  const running = timeline(card([{ id: "b", kind: "tool", name: "Bash", status: "running", input: { command: "make" } }], { state: "running" }), context());
  assert.equal(at(running, "b").querySelector(".tl-lead").textContent, "Run");
  const done = timeline(card([{ id: "r", kind: "tool", name: "Grep", status: "done", input: { pattern: "x" } }]), context());
  assert.equal(at(done, "r").querySelector(".tl-lead").textContent, "Searched");
});

test("a todo list names the step taken up as a label, once until another one starts", () => {
  const todo = (id, now) => ({ id, kind: "tool", name: "TodoWrite", status: "done", input: { todos: ["Read", "Fix"].map((content, index) => ({ content, status: index === now ? "in_progress" : index < now ? "completed" : "pending" })) } });
  const nodes = timeline(card([todo("t1", 0), { id: "x", kind: "text", text: "Reading." }, todo("t2", 0), todo("t3", 1), todo("t4", 2)]), context());
  assert.deepEqual(nodes.filter((node) => node.querySelector(".tl-label")).map((node) => node.textContent), ["Read", "Fix"]);
  assert.ok(at(nodes, "t1").classList.contains("joined"));
});

test("steps are joined by the connector and a message of the person breaks it", () => {
  const nodes = timeline(card(ITEMS), context());
  assert.ok(!at(nodes, "x").classList.contains("joined"));
  assert.ok(at(nodes, "x").classList.contains("links"));
  assert.ok(at(nodes, "r").classList.contains("joined"));
  assert.ok(!at(nodes, "u").classList.contains("joined"));
  assert.ok(!at(nodes, "z").classList.contains("links"));
});

test("a tool row opens and closes its card, and only the row just flipped moves", () => {
  const ctx = context();
  const shut = timeline(card(ITEMS), ctx);
  assert.equal(at(shut, "b").querySelector(".fold"), null);
  let opened = null;
  ctx.toggle = (key) => {
    ctx.toggles.push(key);
    ctx.expanded.add(key);
    opened = timeline(card(ITEMS), ctx);
  };
  at(shut, "b").querySelector(".tl-row").click();
  assert.deepEqual(ctx.toggles, ["b:show"]);
  const fold = at(opened, "b").querySelector(".fold");
  assert.ok(fold.classList.contains("opening"));
  assert.equal(at(opened, "b").querySelector(".tl-row").getAttribute("aria-expanded"), "true");
  assert.equal(fold.querySelector(".codecard-label").textContent, "bash");
  const still = timeline(card(ITEMS), ctx);
  assert.ok(!at(still, "b").querySelector(".fold").classList.contains("opening"));
});

test("a failed command shows its output until it is folded away", () => {
  const ctx = context();
  const nodes = timeline(card(ITEMS), ctx);
  const fold = at(nodes, "f").querySelector(".fold");
  assert.ok(fold);
  assert.equal(fold.querySelector(".codecard-label").textContent, "bash");
  assert.match(fold.querySelector(".t-output").textContent, /runner: timed out/);
  assert.equal(at(nodes, "f").querySelector(".tl-row").textContent.includes("timed out"), false);
  ctx.expanded.add("f:hide");
  assert.equal(at(timeline(card(ITEMS), ctx), "f").querySelector(".fold"), null);
});

test("the whole of an error wraps, columns keep their own scroll, and the program's words come in the person's language", () => {
  const why = `the folder ${"/srv/deep".repeat(30)} cannot be used`;
  const run = (output, more = {}) => at(timeline(card([{ id: "f", kind: "tool", name: "Bash", status: "failed", input: { command: "make" }, output, ...more }]), context()), "f");
  const lines = (node) => node.querySelectorAll(".out-line").map((line) => line.classList.contains("wraps"));
  assert.deepEqual(lines(run(why)), [true]);
  assert.equal(run(why).querySelector(".out-line").textContent, why);
  assert.deepEqual(lines(run("exit status 1:\nNAME    STATE\napi     down\nno pod is ready")), [true, false, false, true]);
  const told = run(why, { told: "a pasta não pode ser usada" });
  assert.equal(told.querySelector(".t-output").textContent, "a pasta não pode ser usada");
  told.querySelector(".copy").click();
  assert.equal(copied.at(-1), why);
  const done = at(timeline(card([{ id: "d", kind: "tool", name: "Bash", status: "done", input: { command: "make" }, output: why }]), { ...context(), expanded: new Set(["d:show"]) }), "d");
  assert.deepEqual(lines(done), [false]);
});

test("a read that failed says so and shows why", () => {
  const node = at(timeline(card([{ id: "r", kind: "tool", name: "Read", status: "failed", input: { file_path: "/repo/src/gone.rs" }, output: "could not read /repo/src/gone.rs" }]), context()), "r");
  assert.ok(node.querySelector(".tl-row.fail"));
  assert.equal(node.querySelector(".code").textContent, "gone.rs");
  assert.equal(node.querySelector(".out-line").textContent, "could not read /repo/src/gone.rs");
});

const looked = (id, more = {}) => ({ id, kind: "tool", name: "Read", status: "done", input: { file_path: `/repo/src/${id}.rs` }, ...more });
const sought = (id, more = {}) => ({ id, kind: "tool", name: "Grep", status: "done", input: { pattern: id }, output: "src/a.rs:1", ...more });
const mused = (id, more = {}) => ({ id, kind: "thought", status: "done", text: "Hm.", took: 2000, ...more });
const drawn = (nodes) => nodes.slice(1).map((node) => [node.dataset.item, node.dataset.holds || ""]);

test("reads, searches and reasoning in a row become one quiet row that opens to them in place", () => {
  const ctx = context();
  const items = [looked("a"), mused("h"), sought("s"), looked("a", { id: "a2" }), looked("b")];
  const shut = at(timeline(card(items), ctx), "a");
  assert.equal(shut.querySelector(".tl-lead").textContent, "Explored the code");
  assert.equal(shut.querySelector(".tl-dim").textContent, "2 files · 1 search");
  assert.equal(shut.querySelector("button.tl-row").getAttribute("aria-expanded"), "false");
  assert.equal(shut.querySelector(".fold"), null);
  shut.querySelector("button.tl-row").click();
  assert.deepEqual(ctx.toggles, ["run-a:show"]);
  const open = at(timeline(card([...items, looked("c")]), ctx), "a");
  assert.equal(open.querySelector(".tl-dim").textContent, "3 files · 1 search");
  assert.deepEqual(open.querySelector(".fold-in").children.map((node) => node.dataset.item), ["a:0", "h:0", "s:0", "a2:0", "b:0", "c:0"]);
});

test("what the person must see breaks a run, and one alone or only reasoning stays as it is", () => {
  const say = { id: "x", kind: "text", text: "Found it." };
  const done = { id: "todo", kind: "tool", name: "TodoWrite", status: "done", input: { todos: [] } };
  const items = [looked("a"), looked("b"), say, looked("c"), looked("gone", { status: "failed", output: "no such file" }), looked("d"), done, sought("s"), edit("e"), mused("h1"), mused("h2")];
  assert.deepEqual(drawn(timeline(card(items), context())), [["a:0", "a b"], ["x:0", ""], ["c:0", ""], ["gone:0", ""], ["d:0", "d s"], ["e:0", "e"], ["h1:0", ""], ["h2:0", ""]]);
});

test("while the agent works the last run is the working row, saying what is read now and counting", () => {
  const now = (items, more) => timeline(card(items, { state: "running", ...more }), context()).slice(1);
  const one = now([looked("a", { status: "running" })]);
  assert.equal(one.length, 1);
  assert.ok(one[0].querySelector(".grid9"));
  assert.equal(one[0].querySelector(".tl-what").textContent, "Reada.rs");
  assert.equal(one[0].querySelector(".count"), null);
  const two = now([looked("a"), sought("s", { status: "running" })]);
  assert.equal(two[0].dataset.item, "a:0");
  assert.equal(two[0].querySelector(".tl-what").textContent, "Searchs");
  assert.equal(two[0].querySelector(".count").textContent, "1 file · 1 search");
  const thinking = now([looked("a"), mused("h", { status: "running" })]);
  assert.equal(thinking.length, 1);
  assert.equal(thinking[0].querySelector(".tl-lead").textContent, "Thinking...");
  const over = now([looked("a"), { id: "x", kind: "text", text: "Found." }]);
  assert.equal(over[0].querySelector(".tl-lead").textContent, "Read");
  assert.ok(over.at(-1).classList.contains("working"));
  const asked = now([looked("a"), looked("b", { status: "running" }), { id: "k", kind: "ask", ask: "permission", status: "pending", tool: "Read" }]);
  assert.ok(asked[1].querySelector(".tl-row.wait"));
});

test("the answer to a permission is a mark on the command it allowed, and only a refusal or a lasting one is told", () => {
  const command = "cd /repo/api && pnpm db:migrate";
  const run = (id, more = {}) => ({ id, kind: "tool", name: "Bash", status: "done", input: { command }, output: "ok", ...more });
  const answer = (id, more) => ({ id, kind: "ask", ask: "permission", tool: "Bash", input: { command }, status: "answered", by: { id: "ana", name: "Ana Souza" }, settled: 1, ...more });
  const items = [run("a"), answer("k1", { answer: "Yes", choice: "yes" }), run("b"), answer("k2", { answer: "Always allow pnpm", choice: "always" }), run("c", { status: "failed", output: "refused" }), answer("k3", { answer: "No", choice: "no" })];
  const nodes = timeline(card(items), { ...context(), expanded: new Set(["a:show"]) });
  assert.deepEqual(nodes.slice(1).map((node) => node.dataset.item), ["a:0", "b:0", "c:0"]);
  assert.equal(at(nodes, "a").querySelector(".code").textContent, "pnpm db:migrate");
  assert.equal(at(nodes, "a").querySelector(".cmdline").textContent, `$${command}`);
  assert.match(at(nodes, "a").querySelector(".tl-answer").dataset.tip, /^Yes · Ana Souza · /);
  assert.match(at(nodes, "a").querySelector(".tl-asked").textContent, /^Yes · Ana Souza · /);
  assert.equal(at(nodes, "a").querySelector(".tl-answer-said"), null);
  assert.equal(at(nodes, "b").querySelector(".tl-answer-said").textContent, "Always allow pnpm");
  const refusal = at(nodes, "c").querySelector(".tl-answer");
  assert.ok(refusal.classList.contains("bad"));
  assert.equal(refusal.textContent, "");
  assert.match(at(nodes, "c").querySelector(".tl-asked").textContent, /^No · Ana Souza · /);
});

test("folding decides what opens by itself and what a closed command says", () => {
  const expanded = new Set();
  assert.equal(opened({ id: "a", status: "done" }, expanded), false);
  assert.equal(opened({ id: "a", status: "failed" }, expanded), true);
  assert.equal(flipKey({ id: "a", status: "failed" }), "a:hide");
  expanded.add("a:show");
  assert.equal(opened({ id: "a", status: "done" }, expanded), true);
  assert.deepEqual(outcome({ status: "failed", output: "" }), { text: "Failed", tone: "bad", why: "", within: false });
  assert.deepEqual(outcome({ status: "running" }), { text: "Running…", tone: "" });
  const lines = Array.from({ length: 10 }, (_, index) => String(index));
  assert.deepEqual(cut(lines, false), { head: ["0", "1"], hidden: 4, tail: ["6", "7", "8", "9"] });
  assert.equal(cut(lines, true).hidden, 0);
});

test("a running task ends with the working row, and a tool waiting for an answer waits in its tone", () => {
  const items = [{ id: "s", kind: "tool", name: "Bash", status: "running", input: { command: "pnpm db:migrate" } }, { id: "k", kind: "ask", ask: "permission", status: "pending", tool: "Bash" }];
  const nodes = timeline(card(items, { state: "running", startedAt: 1 }), context());
  assert.ok(at(nodes, "s").querySelector(".tl-row.wait"));
  const last = nodes[nodes.length - 1];
  assert.ok(last.matches("div.tl-step.working"));
  assert.ok(last.classList.contains("joined"));
});

test("a plan waiting for its verdict is shown whole, and a decided one folds into a row followed by who approved it", () => {
  const plan = { id: "pl", kind: "plan", plan: "# Refund flow\n\n1. Add the endpoint" };
  const waiting = timeline(card([plan], { planState: "pending" }), context());
  assert.equal(at(waiting, "pl").querySelector("header").textContent, "Refund flow");
  assert.ok(at(waiting, "pl").className.includes("plan-doc"));
  const decided = timeline(card([plan, { id: "v", kind: "verdict", approved: true, by: { id: "p1", name: "Ana Lima" } }]), context());
  assert.equal(at(decided, "pl").querySelector(".tl-name").textContent, "Refund flow");
  assert.ok(!at(decided, "pl").className.includes("plan-doc"));
  assert.equal(at(decided, "v").querySelector(".tl-lead").textContent, "Approved");
  assert.equal(at(decided, "v").querySelector(".tl-who").getAttribute("aria-label"), "Ana Lima");
  const kept = timeline(card([plan, { id: "v", kind: "verdict", approved: false, said: "Smaller steps" }]), context());
  assert.equal(at(kept, "v").querySelector(".tl-dim").textContent, "Smaller steps");
});

test("once a plan is approved, the planning before it folds into the plan row, so the timeline opens with brief, plan and approval", () => {
  const items = [
    { id: "n", kind: "note", text: "Branch task/x" },
    { id: "r", kind: "tool", name: "Read", status: "done", input: { file_path: "/repo/a.rs" } },
    { id: "pl", kind: "plan", plan: "# Refund\n\n1. Fix" },
    { id: "v", kind: "verdict", approved: true },
    { id: "e", kind: "tool", name: "Read", status: "done", input: { file_path: "/repo/b.rs" } },
  ];
  const ctx = context();
  const shut = timeline(card(items, { planState: "accepted" }), ctx);
  assert.deepEqual(shut.map((node) => node.dataset.item), ["brief", "pl:0", "v:0", "e:0"]);
  ctx.expanded.add("pl:show");
  const open = timeline(card(items, { planState: "accepted" }), ctx);
  const more = at(open, "pl").querySelector("button.link");
  assert.equal(more.textContent, "How it was planned · 2 steps");
  more.click();
  const all = timeline(card(items, { planState: "accepted" }), ctx);
  assert.deepEqual(at(all, "pl").querySelector(".tl-history").children.map((node) => node.dataset.item), ["n:0", "r:0"]);
  assert.equal(timeline(card(items, { planState: "accepted" }), { ...context(), plain: true }).length, 5);
});

test("a task that failed offers Retry and Stop under the failure, and once stopped says so", () => {
  const ran = [];
  const ctx = { ...context(), retry: () => ran.push("retry"), choose: () => ran.push("choose"), halt: () => ran.push("halt") };
  const items = [{ id: "o", kind: "error", text: "overloaded" }];
  const failed = at(timeline(card(items, { state: "failed" }), ctx), "o");
  failed.querySelector(".btn.primary").click();
  failed.querySelector(".say.no").click();
  assert.deepEqual(ran, ["retry", "halt"]);
  assert.equal(failed.querySelector(".btn.primary").textContent, "Retry↵");
  assert.equal(failed.querySelector(".btn.ghost").textContent, "Choose another model");
  const conflict = at(timeline(card(items, { state: "failed", pull: { number: 7, state: "OPEN", mergeable: "CONFLICTING" } }), ctx), "o");
  assert.equal(conflict.querySelector(".btn.primary"), null);
  assert.equal(conflict.querySelector(".btn").textContent, "Retry");
  assert.equal(at(timeline(card(items, { state: "idle" }), ctx), "o").querySelector(".tl-fail-acts"), null);
  assert.equal(at(timeline(card(items, { state: "failed" }), { ...ctx, halted: true }), "o").querySelector(".tl-halt").textContent, "Stopped");
  const bare = timeline(card([{ id: "n", kind: "note", text: "Stopped by a restart" }], { state: "failed" }), ctx);
  assert.equal(bare[bare.length - 1].querySelector(".tl-lead").textContent, "Paused");
  bare[bare.length - 1].querySelector(".btn").click();
  assert.deepEqual(ran, ["retry", "halt", "retry"]);
});

test("what waits for the person comes last under Waiting on you, in place of the tool row and the working row", () => {
  const items = [{ id: "s", kind: "tool", name: "Bash", status: "running", input: { command: "pnpm db:migrate" } }, { id: "k", kind: "ask", ask: "permission", status: "pending", tool: "Bash" }];
  const body = document.createElement("section");
  const nodes = timeline(card(items, { state: "running" }), { ...context(), waiting: () => ({ key: "ask-1", hint: "Migrate", body }) });
  assert.equal(at(nodes, "s"), undefined);
  const last = nodes[nodes.length - 1];
  assert.equal(last.querySelector(".tl-lead").textContent, "Waiting on you");
  assert.equal(last.querySelector(".tl-ask").firstChild, body);
  assert.equal(nodes.filter((node) => node.classList.contains("working")).length, 0);
});

test("a permission offers Accept on Y and Dismiss on N, then the quieter always choice the tool has on A", () => {
  const ids = (ask) => permissionMenu(ask).map((choice) => choice.id);
  assert.deepEqual(ids({ tool: "Bash" }), ["yes", "no"]);
  assert.deepEqual(ids({ tool: "Bash", always: "pnpm" }), ["yes", "no", "always"]);
  const edit = permissionMenu({ tool: "Edit" });
  assert.deepEqual(edit.map((choice) => choice.label.textContent), ["Accept", "Dismiss", "Yes, allow all edits this session"]);
  assert.deepEqual(edit.map((choice) => choice.key), ["Y", "N", "A"]);
  assert.ok(edit[0].label.matches("span.say.yes"));
  assert.ok(edit[1].label.matches("span.say.no"));
  const shown = permissionShown({ tool: "Bash", input: { command: "pnpm db:migrate --name v2" } }, "/repo");
  assert.ok(shown.matches("div.cmd"));
  assert.equal(shown.querySelector(".cmdline").textContent, "$pnpm db:migrate --name v2");
  const edited = permissionShown({ tool: "Edit", input: { file_path: "/repo/a.ts", old_string: "a", new_string: "b" } }, "/repo");
  assert.ok(edited.querySelector(".codecard-label"));
});

test("an inline permission shows its command with Accept, Dismiss and a quieter Always allow, and says what was answered", () => {
  const chosen = [];
  const shown = permissionInline({ tool: "Bash", always: "pnpm db:migrate", input: { command: "pnpm db:migrate" } }, "/repo", { choose: (id) => chosen.push(id) });
  assert.equal(shown.querySelector(".cmdline").textContent, "$pnpm db:migrate");
  const buttons = shown.querySelectorAll("button.say");
  assert.deepEqual(buttons.map((button) => button.textContent), ["AcceptY", "DismissN", "Always allow pnpm db:migrate"]);
  assert.equal(buttons[2].dataset.tip, "Always allow pnpm db:migrate");
  buttons.forEach((button) => button.click());
  assert.deepEqual(chosen, ["yes", "no", "always"]);
  assert.equal(permissionInline({ tool: "Bash", input: {} }, "/repo", { choose: () => {} }).querySelectorAll("button.say").length, 2);
  assert.ok(permissionInline({ tool: "Bash", input: {} }, "/repo", { choose: () => {}, busy: "yes" }).querySelector("button.say.yes.sent"));
  assert.equal(allowedSaid({ tool: "Bash" }, "yes"), "Command allowed");
  assert.equal(allowedSaid({ tool: "Edit" }, "yes"), "Allowed");
  assert.equal(allowedSaid({ tool: "Bash" }, "always"), "Always allowed");
  assert.equal(allowedSaid({ tool: "Bash" }, "no"), "Dismissed");
});

test("a permission shows the whole of what it asks for, in a preview the keyboard reaches", () => {
  const many = Array.from({ length: 60 }, (_, index) => `line ${index}`).join("\n");
  const written = permissionShown({ tool: "Write", input: { file_path: "/repo/a.ts", content: many } }, "/repo");
  assert.equal(written.querySelectorAll("div.snip").length, 60);
  assert.equal(written.querySelector(".snippet").getAttribute("tabindex"), "0");
  const cell = permissionShown({ tool: "NotebookEdit", input: { notebook_path: "/repo/a.ipynb", cell_id: "c3", edit_mode: "insert", new_source: "print(1)" } }, "/repo");
  assert.equal(cell.querySelector(".snippet").textContent, "+print(1)");
  assert.equal(cell.querySelector(".codecard-label").textContent, "a.ipynbinsert c3+1");
  const called = permissionShown({ tool: "mcp__docs__write", input: { body: `${"x".repeat(9000)}END` } }, "/repo");
  assert.ok(called.querySelector("pre.ask-preview").textContent.endsWith('END"\n}'));
  assert.equal(called.querySelector("pre.ask-preview").getAttribute("tabindex"), "0");
  assert.equal(permissionShown({ tool: "Bash", input: { command: "ls" } }, "/repo").getAttribute("tabindex"), "0");
});

test("the always choice says in its own text what it allows", () => {
  assert.equal(alwaysOf({ tool: "Bash" }), null);
  const command = alwaysOf({ tool: "Bash", always: "Bash(npm install:*)" });
  assert.equal(command.label.textContent, "Always allow Bash(npm install:*)");
  assert.equal(command.text, "Always allow Bash(npm install:*)");
  assert.equal(alwaysOf({ tool: "Edit" }).label.textContent, "Yes, allow all edits this session");
});

test("an answered permission and question name what was answered", () => {
  assert.deepEqual(askedRow({ ask: "permission", status: "expired", tool: "Edit", input: { file_path: "/repo/a.rs" } }, "/repo"), { glyph: "shield", tone: "fail", lead: "Not answered", code: "Edit a.rs" });
  assert.equal(askedRow({ ask: "review" }, ""), null);
});

test("the question's keys pick by number, open Other after the choices and submit with enter", () => {
  assert.deepEqual(questionKey("2", { count: 3, writes: true }), { pick: 1 });
  assert.deepEqual(questionKey("4", { count: 3, writes: true }), { other: true });
  assert.equal(questionKey("4", { count: 3, writes: false }), null);
  assert.deepEqual(questionKey("Enter", { count: 3, writes: false }), { submit: true });
  assert.equal(questionKey("x", { count: 3, writes: false }), null);
  const ask = { questions: [{ header: "Rounding", text: "Round each?", choices: [{ label: "Only the total" }, { label: "Each" }] }] };
  const picks = [];
  const others = [];
  const shown = questionCard(ask, [], others, (index, label, single) => picks.push([index, label, single]), (index, text) => (others[index] = text), () => picks.push("sent"));
  document.body.append(shown);
  const press = (key, target = document.body) => heard.keydown.forEach((listener) => listener({ key, target, preventDefault() {} }));
  press("2");
  assert.deepEqual(picks, [[0, "Each", true]]);
  assert.equal(shown.querySelectorAll("kbd").map((each) => each.textContent).join(" "), "1 2 3 ↵");
  press("3");
  assert.equal(others[0], "");
  assert.ok(shown.querySelector("label.askq-opt.other.open"));
  press("1", shown.querySelector("input"));
  assert.equal(picks.length, 1);
  shown.remove();
  press("1");
  assert.equal(picks.length, 1);
  assert.deepEqual(answersOf(ask, [new Set(["Each"])], [" more "]), [["Each", "more"]]);
});

test("a question card being sent marks what goes and takes no other answer", () => {
  const ask = { questions: [{ header: "Rounding", text: "Round each?", choices: [{ label: "Only the total" }, { label: "Each" }] }] };
  const picks = [];
  const card = (sending) => questionCard(ask, [], [], (index, label) => picks.push(label), () => {}, () => picks.push("sent"), sending);

  const idle = card();
  assert.equal(idle.getAttribute("aria-busy"), null);
  assert.equal(idle.querySelector(".askq-sending"), null);

  const clicked = card({ label: "Each" });
  assert.equal(clicked.getAttribute("aria-busy"), "true");
  assert.equal(clicked.querySelector(".askq-opt.on").textContent, "EachSending…");

  const submitted = card({ submit: true });
  assert.equal(submitted.querySelector(".btn").textContent, "Sending…");
  assert.equal(submitted.querySelector(".askq-sending"), null);

  document.body.append(submitted);
  heard.keydown.forEach((listener) => listener({ key: "2", target: document.body, preventDefault() {} }));
  assert.deepEqual(picks, []);
  submitted.remove();
});

test("a copy button copies its text and its tooltip turns to Copied", () => {
  const button = copyButton("cargo test");
  assert.equal(button.dataset.tip, "Copy");
  button.click();
  assert.deepEqual(copied.slice(-1), ["cargo test"]);
  assert.ok(button.classList.contains("done"));
  assert.equal(button.dataset.tip, "Copied");
  assert.equal(button.getAttribute("aria-label"), "Copied");
});

test("an edit lists the lines it removes before the lines that replace them", () => {
  const block = diffBlock({ rows: rowsOf(["let a = 1;"], ["let a = 2;", "let b = 3;"]), open: true });
  const kinds = block.querySelectorAll("div.snip").map((row) => [...row.classes].find((name) => name !== "snip"));
  assert.deepEqual(kinds, ["del", "add", "add"]);
});

test("a quote left open by the part that changed is still drawn", () => {
  const block = diffBlock({ rows: rowsOf(["post('/refund', refund);"], ["post('/orders/:id', create);"]), open: true });
  assert.deepEqual(block.querySelectorAll(".t").map((line) => line.textContent), ["post(&#39;/refund&#39;, refund);", "post(&#39;/orders/:id&#39;, create);"]);
});

test("a finished thought is a quiet folded row with how long it took, and opens to its plain text", () => {
  const items = [
    { id: "u", kind: "user", text: "Split the bill" },
    { id: "th", kind: "thought", status: "done", text: "The split adds up.\n\nThe receipt <b>prints</b> a discount.", took: 5200 },
    { id: "x", kind: "text", text: "Reading it." },
  ];
  const ctx = context();
  const shut = timeline(card(items), ctx);
  const row = at(shut, "th").querySelector(".tl-row");
  assert.equal(row.tagName, "BUTTON");
  assert.ok(row.classList.contains("quiet"));
  assert.equal(row.querySelector(".tl-lead").textContent, "Thought");
  assert.equal(row.querySelector(".tl-dim").textContent, "5s");
  assert.equal(row.getAttribute("aria-expanded"), "false");
  assert.equal(at(shut, "th").querySelector(".fold"), null);
  row.click();
  const open = timeline(card(items), ctx);
  const text = at(open, "th").querySelector(".thought-text");
  assert.deepEqual(text.querySelectorAll("p").map((part) => part.textContent), ["The split adds up.", "The receipt <b>prints</b> a discount."]);
  assert.equal(text.querySelector("b"), null);
});

test("a thought still streaming shows thinking with its text arriving, and no second working row", () => {
  const items = [
    { id: "u", kind: "user", text: "Split the bill" },
    { id: "th", kind: "thought", status: "running", text: "The split adds" },
  ];
  const nodes = timeline(card(items, { state: "running" }), context());
  const live = at(nodes, "th");
  assert.ok(live.querySelector(".grid9"));
  assert.equal(live.querySelector(".tl-lead").textContent, "Thinking...");
  assert.equal(live.querySelector(".thought-text").textContent, "The split adds");
  assert.equal(nodes.filter((node) => node.classList.contains("working")).length, 0);
  const left = timeline(card(items, { state: "idle" }), context());
  assert.equal(at(left, "th").querySelector(".tl-lead").textContent, "Thought");
  assert.equal(at(left, "th").querySelector(".tl-dim"), null);
  const after = timeline(card([...items.slice(0, 1), { ...items[1], status: "done", took: 61000 }], { state: "running" }), context());
  assert.equal(at(after, "th").querySelector(".tl-dim").textContent, "1m 1s");
  assert.equal(after.filter((node) => node.classList.contains("working")).length, 1);
});

const edit = (id, more = {}) => ({ id, kind: "tool", name: "Edit", status: "done", input: { file_path: `/repo/src/${id}.ts`, old_string: "a", new_string: "b" }, ...more });

test("an edited file opens to its changed lines, six at most until the rest is opened in place", () => {
  const ctx = context();
  const input = { file_path: "/repo/src/a.ts", old_string: "same\nold\nend", new_string: `same\n${Array.from({ length: 9 }, (_, at) => `new ${at}`).join("\n")}\nend` };
  const items = [edit("a", { input })];
  const line = at(timeline(card(items), ctx), "a");
  assert.equal(line.querySelector(".delta").textContent, "+9−1");
  assert.equal(line.querySelector(".tl-dim"), null);
  line.querySelector(".tl-row").click();
  const shut = at(timeline(card(items), ctx), "a");
  assert.equal(shut.querySelector(".tl-row").getAttribute("aria-expanded"), "true");
  assert.equal(shut.querySelector(".ed-dir").textContent, "src");
  assert.deepEqual(shut.querySelectorAll(".snip").map((row) => row.textContent.replace(/^ /, "")), ["-old", "+new 0", "+new 1", "+new 2", "+new 3", "+new 4"]);
  assert.equal(shut.querySelector(".more").textContent, "4 more lines");
  shut.querySelector(".more").click();
  const open = at(timeline(card(items), ctx), "a");
  assert.equal(open.querySelectorAll(".snip").length, 10);
  assert.equal(open.querySelector(".more").textContent, "Show less");
});

test("a huge change opened in place draws a bounded part and sends to the review for the rest", () => {
  const seen = [];
  const ctx = { ...context(), reviewFile: (path) => seen.push(path) };
  ctx.expanded.add("a");
  const content = Array.from({ length: 5000 }, (_, at) => `row ${at}`).join("\n");
  const node = at(timeline(card([{ ...edit("a"), name: "Write", input: { file_path: "/repo/a", content } }]), ctx), "a");
  assert.equal(node.querySelectorAll(".snip").length, 400);
  const bars = node.querySelectorAll(".more");
  assert.deepEqual(bars.map((bar) => bar.textContent), ["Show less", "4600 more lines"]);
  bars[1].click();
  assert.deepEqual(seen, ["a"]);
});

const again = (id, path, more = {}) => edit(id, { input: { file_path: `/repo/${path}`, old_string: "a", new_string: `${id}\nb` }, ...more });
const lines = (nodes) => nodes.filter((node) => node.classList.contains("tl-filed")).map((node) => [node.querySelector(".tl-what").textContent, node.dataset.holds]);

test("a stretch of edits is one line per file, and the reads and reasoning between them are one row before it", () => {
  const items = [mused("h"), again("e1", "core/tests.rs"), again("e2", "core/tests.rs"), looked("r"), mused("h2"), again("e3", "page/tests.rs"), sought("s"), again("e4", "a.ts"), again("e5", "core/tests.rs")];
  const nodes = timeline(card(items), context()).slice(1);
  assert.deepEqual(nodes.map((node) => node.dataset.item), ["h:0", "e3:0", "e4:0", "e1:0"]);
  assert.equal(nodes[0].dataset.holds, "h r h2 s");
  assert.deepEqual(lines(nodes), [["page/tests.rs", "e3"], ["a.ts", "e4"], ["core/tests.rs3×", "e1 e2 e5"]]);
  assert.equal(nodes[3].querySelector(".delta").textContent, "+6−3");
  assert.equal(nodes[3].querySelector(".tl-row").getAttribute("aria-label"), "Edited core/tests.rs 3× +6 −3");
  const thoughts = timeline(card([mused("h"), again("e1", "a.ts"), mused("h2"), again("e2", "b.ts")]), context()).slice(1);
  assert.deepEqual(thoughts.map((node) => [node.dataset.item, node.dataset.holds]), [["h:0", "h h2"], ["e1:0", "e1"], ["e2:0", "e2"]]);
  assert.equal(thoughts[0].querySelector(".tl-lead").textContent, "Thought");
});

test("a text, a command, a failed edit and a plan's file end a stretch, and the failed one stays with its reason", () => {
  const say = { id: "x", kind: "text", text: "Now the page." };
  const ran = { id: "b", kind: "tool", name: "Bash", status: "done", input: { command: "ls" }, output: "" };
  const plan = again("p", ".agents/plans/x.md");
  const lost = again("f", "a.ts", { status: "failed", output: "old text not found" });
  const items = [again("e1", "a.ts"), say, again("e2", "a.ts"), ran, again("e3", "a.ts"), lost, again("e4", "a.ts"), plan, again("e5", "a.ts"), looked("r")];
  const nodes = timeline(card(items), context()).slice(1);
  assert.deepEqual(nodes.map((node) => node.dataset.item.replace(":0", "")), ["e1", "x", "e2", "b", "e3", "f", "e4", "p", "e5", "r"]);
  assert.match(at(nodes, "f").textContent, /old text not found/);
});

test("the file being edited is the last line, open on its latest change, and closes when another begins", () => {
  const now = (items, ctx = context(), more = {}) => timeline(card(items, { state: "running", ...more }), ctx).slice(1);
  const first = [again("e1", "a.ts"), again("e2", "a.ts")];
  const one = now(first);
  assert.equal(one.length, 1);
  assert.ok(one[0].classList.contains("live") && one[0].querySelector(".grid9"));
  assert.deepEqual(one[0].querySelectorAll(".snip").map((row) => row.textContent), ["-a", "+e2", "+b"]);
  const next = now([...first, again("e3", "b.ts", { status: "running" })]);
  assert.deepEqual(next.map((node) => Boolean(node.querySelector(".ed-card"))), [false, true]);
  const reading = now([...first, looked("r", { status: "running" })]);
  assert.deepEqual(reading.map((node) => [node.dataset.item, node.classList.contains("live")]), [["e1:0", false], ["r:0", true]]);
  assert.ok(reading[0].querySelector(".ed-card"));
  const said = now([...first, { id: "x", kind: "text", text: "Done with it." }]);
  assert.equal(said[0].querySelector(".ed-card"), null);
  assert.equal(now(first, context(), { state: "idle" })[0].querySelector(".ed-card"), null);
  const held = { ...context(), near: () => new Set(["e1"]) };
  assert.equal(now([...first, again("e3", "b.ts")], held)[0].querySelector(".ed-card"), null);
  assert.ok(now([...first, again("e3", "b.ts")], { ...held, reads: () => true })[0].querySelector(".ed-card"));
  const asked = now([...first, again("e3", "b.ts", { status: "running" }), { id: "k", kind: "ask", ask: "permission", status: "pending", tool: "Edit" }]);
  assert.ok(at(asked, "e3").querySelector(".tl-row.wait"));
});

test("what the person opened or closed by hand stays so, and shows every edit of the file in order", () => {
  const ctx = context();
  const items = [again("e1", "a.ts"), again("e2", "a.ts")];
  const open = (more, list = items) => (timeline(card(list, more), ctx), at(timeline(card(list, more), ctx), "e1"));
  open({ state: "running" }).querySelector(".tl-row").click();
  assert.equal(open({ state: "running" }).querySelector(".ed-card"), null);
  open({ state: "running" }).querySelector(".tl-row").click();
  assert.deepEqual(open({ state: "running" }).querySelectorAll(".ed-part").map((part) => part.querySelectorAll(".snip")[1].textContent), ["+e1", "+e2"]);
  assert.equal(open({}, [...items, again("e3", "b.ts")]).querySelectorAll(".ed-part").length, 2);
  open({}).querySelector(".tl-row").click();
  assert.equal(open({}).querySelector(".ed-card"), null);
});

test("a line keeps its element while its file is edited again, and the others are not built anew", () => {
  const ctx = { ...context(), kept: createKept() };
  const items = [again("e1", "a.ts"), again("e2", "b.ts")];
  const [, a, b] = timeline(card(items), ctx);
  const inside = a.children[0];
  const [, a2, b2] = timeline(card([...items, again("e3", "b.ts")]), ctx);
  assert.equal(a2, a);
  assert.equal(a2.children[0], inside);
  assert.equal(b2, b);
  assert.equal(b2.querySelector(".tl-dim").textContent, "2×");
});

test("a failed edit says why and shows no lines", () => {
  const items = [edit("r", { status: "running" }), edit("f", { status: "failed", output: "old text not found" })];
  const nodes = timeline(card(items, { state: "running" }), { ...context(), reviewFile: () => {} });
  assert.equal(at(nodes, "r").querySelector(".ed-card"), null);
  const failed = at(nodes, "f");
  assert.equal(failed.querySelector(".ed-why").textContent, "old text not found");
  assert.equal(failed.querySelector(".snip"), null);
  assert.equal(failed.querySelector(".icon-btn"), null);
  const told = at(timeline(card([edit("f", { status: "failed", output: "old text\nnot found", told: "não encontrado" })]), context()), "f");
  assert.equal(told.querySelector(".ed-why").textContent, "não encontrado");
  told.querySelector(".copy").click();
  assert.equal(copied.at(-1), "old text\nnot found");
});

test("an empty or binary change has no lines, and a very long line is cut around what changed", () => {
  const write = (id, content) => ({ id, kind: "tool", name: "Write", status: "done", input: { file_path: `/repo/${id}`, content } });
  const long = "x".repeat(5000);
  const nodes = timeline(card([write("empty", ""), write("bin", "a\0b"), edit("wide", { input: { file_path: "/repo/w", old_string: `${long}1`, new_string: `${long}2` } })]), { ...context(), expanded: new Set(["empty:open", "bin:open", "wide:open"]) });
  assert.equal(at(nodes, "empty").querySelector(".snip"), null);
  assert.equal(at(nodes, "bin").querySelector(".snip"), null);
  const lines = at(nodes, "wide").querySelectorAll(".snip").map((row) => row.querySelector(".t").textContent);
  assert.deepEqual(lines.map((line) => line.length), [42, 42]);
  assert.deepEqual(lines.map((line) => line.at(-1)), ["1", "2"]);
});

test("an open file leads to its place in the review, and the plan's own file keeps its row", () => {
  const seen = [];
  const plan = { id: "p", kind: "tool", name: "Write", status: "done", input: { file_path: "/repo/.agents/plans/x.md", content: "# Plan" } };
  const nodes = timeline(card([edit("a"), plan]), { ...context(), expanded: new Set(["a:open"]), reviewFile: (path) => seen.push(path) });
  at(nodes, "a").querySelector(".icon-btn").click();
  assert.deepEqual(seen, ["src/a.ts"]);
  assert.equal(at(nodes, "p").querySelector(".ed-card"), null);
  assert.equal(at(nodes, "p").querySelector(".tl-lead").textContent, "Wrote");
});

test("a plan's file that was refused says it failed and why, and offers no plan to open", () => {
  const plan = { id: "p", kind: "tool", name: "Write", status: "failed", ok: false, input: { file_path: "/repo/.agents/plans/x.md", content: "# Plan" }, output: "blocked: that folder is protected" };
  const ctx = context();
  const node = at(timeline(card([plan]), ctx), "p");
  assert.equal(node.querySelector(".ed-why").textContent, "blocked: that folder is protected");
  assert.equal(node.querySelector(".delta"), null);
  assert.equal(node.querySelector(".snip"), null);
  assert.doesNotMatch(node.textContent, /Wrote|Open plan/);
  node.querySelector(".ed-fold").click();
  const shut = at(timeline(card([plan]), ctx), "p");
  assert.equal(shut.querySelector(".tl-lead").textContent, "Write");
  assert.match(shut.textContent, /blocked: that folder is protected$/);
});

test("an edit made by a script is a line after the script's row", () => {
  const script = { id: "s", kind: "tool", name: "REPL", status: "running", input: { code: "await Edit(change)" } };
  const nodes = timeline(card([script, edit("a")], { state: "running" }), context());
  assert.equal(at(nodes, "s").querySelector(".ed-card"), null);
  assert.equal(at(nodes, "a").querySelector(".code").textContent, "a.ts");
});

const bg = (id, more) => ({ id, kind: "tool", status: "done", input: {}, output: "", ...more });
const start = (id = "b1", command = "npm test") => bg(id, { name: "Bash", input: { command, run_in_background: true }, output: "Started bg_1 in the background. Read its output with TaskOutput." });
const poll = (id, output, more = {}) => bg(id, { name: "TaskOutput", input: { task_id: "bg_1" }, output, ...more });
const drawnRows = (items, more = {}) => timeline({ id: "bg", column: "working", state: "idle", items, ...more }, { expanded: new Set(), toggle() {}, plain: true, ...more.ctx });
const saidIn = (node) => node.children[0].textContent;

test("a command in the background tells its own result, and every poll of it is one row naming it", () => {
  const items = [start(), poll("t1", "running\ncompiling"), { id: "x", kind: "text", text: "Still going" }, poll("t2", "running\n(no new output)"), poll("t3", "exited with status 1\nboom\n")];
  const nodes = drawnRows(items);
  assert.deepEqual(nodes.map((node) => node.dataset.item), ["b1:0", "x:0", "t1:0"]);
  assert.equal(saidIn(nodes[0]), "Rannpm testExit 1");
  assert.equal(saidIn(nodes[2]), "Read the output ofnpm testExit 1");
  assert.equal(nodes[2].dataset.holds, "t1 t2 t3");
  const open = drawnRows(items, { ctx: { expanded: new Set(["poll-t1:show", "b1:show"]) } });
  for (const node of [open[0], open[2]]) assert.ok(node.textContent.includes("compiling") && node.textContent.includes("boom"));
  assert.ok(!open[0].textContent.includes("Started bg_1"));
});

test("while it runs it says so, and with nothing read it only says where it is", () => {
  assert.equal(saidIn(drawnRows([start()])[0]), "Rannpm testIn the background");
  const live = drawnRows([start(), poll("t1", "", { status: "running" })], { state: "running" });
  assert.equal(saidIn(live[0]), "Rannpm testRunning…");
  assert.equal(saidIn(live[1]), "Reading the output ofnpm testRunning…");
});

test("a status 0 claims nothing the command's own last line denies", () => {
  const passed = { passed: 41, failed: 0, ok: true };
  const said = (output, tests) => saidIn(drawnRows([start(), poll("t1", output, { tests })])[1]);
  assert.equal(said("exited with status 0\n41 passed", passed), "Read the output ofnpm test41 passed");
  assert.equal(said("exited with status 0\n41 passed\nexit 101", passed), "Read the output ofnpm testexit 101");
  assert.equal(said("exited with status 0\nexit 101"), "Read the output ofnpm testexit 101");
});

test("an id used again belongs to its latest command, one never started is named by its id, and a stop is told on both", () => {
  const again = drawnRows([start("b1", "old"), poll("t1", "exited with status 0\ndone"), start("b2", "new"), poll("t2", "stopped\n")]);
  assert.deepEqual(again.map(saidIn), ["Ranold", "Read the output ofold", "RannewStopped", "Read the output ofnewStopped"]);
  assert.equal(saidIn(drawnRows([poll("t1", "exited with status 0\nhi")])[0]), "Read the output ofbg_1");
  const stop = bg("s", { name: "TaskStop", input: { task_id: "bg_1" }, output: "stopped\n(no new output)" });
  assert.deepEqual(drawnRows([start(), stop]).map(saidIn), ["Rannpm testStopped", "Stoppednpm test"]);
});

test("every tool the program has says a verb of its own, and only a connector's keeps its name", async () => {
  const { readdirSync, readFileSync } = await import("node:fs");
  const { named } = await import("../page/verbs.js");
  const root = new URL("../../../../", import.meta.url);
  const found = new Set();
  const walk = (folder) => {
    for (const each of readdirSync(folder, { withFileTypes: true })) {
      if (each.isDirectory()) walk(new URL(`${each.name}/`, folder));
      else if (each.name.endsWith(".rs") && each.name !== "tests.rs") for (const [, block] of readFileSync(new URL(each.name, folder), "utf8").matchAll(/impl Tool for [^{]+\{([\s\S]*?)\n\}/g)) found.add(block.match(/fn name\(&self\)[^{]*\{\s*"(\w+)"/)?.[1]);
    }
  };
  for (const folder of ["cli/src/tools/", "cli/src/mail/", "cli/native/development-workflow/src/", "core/crates/harness/src/engine/"]) walk(new URL(folder, root));
  found.delete(undefined);
  assert.ok(found.size >= 30, String(found.size));
  assert.deepEqual([...found].filter((name) => !named(name)), []);
  assert.equal(named("mcp__sentry__issues"), false);
});

test("in a long task only the rows that changed are built again", async () => {
  const { createKept } = await import("../page/kept.js");
  const items = Array.from({ length: 300 }, (_, at) => (at % 2 ? { id: `n${at}`, kind: "thought", status: "done", text: `T${at}`, took: 1 } : { id: `n${at}`, kind: "text", text: `Say ${at}` }));
  const ctx = { expanded: new Set(), toggle() {}, kept: createKept(), waiting: () => null };
  const draw = (some) => timeline({ id: "long", title: "Long", column: "working", state: "idle", items: structuredClone(some) }, ctx);
  const first = draw(items);
  const made = document.createElement;
  let count = 0;
  document.createElement = (tag) => ((count += 1), made(tag));
  assert.ok(draw(items).every((node, at) => node === first[at]));
  assert.equal(count, 0);
  ctx.expanded.add("n5:show");
  const opened = draw(items);
  assert.ok(opened.every((node, at) => node === first[at]));
  assert.ok(opened[6].textContent.includes("T5"));
  assert.ok(count > 0 && count < 40, String(count));
  document.createElement = made;
  assert.equal(draw([...items, { id: "new", kind: "text", text: "More" }]).length, first.length + 1);
});

test("a command that worked says nothing beside its row, never the last line it printed", () => {
  const said = (more) => outcome({ name: "Bash", status: "done", ...more });
  assert.equal(said({ output: "one\ntwo" }).text, "");
  assert.equal(said({ output: "}\n" }).text, "");
  assert.deepEqual(said({ output: "built\nexit 2" }), { text: "exit 2", tone: "bad" });
  assert.deepEqual(said({ output: "sh: line 1: gh: command not found", missing: "gh" }), { text: "gh not found", tone: "bad" });
  assert.equal(outcome({ name: "Grep", status: "done", output: "exit 2" }).text, "");
});

test("a command is named by what it is for, with the command itself a click away", () => {
  const item = { id: "x", kind: "tool", name: "Bash", status: "done", input: { command: "cat rail.js | head -170", description: "Read the sidebar" }, output: "}" };
  const shut = at(timeline(card([item]), context()), "x").querySelector(".tl-row");
  assert.equal(shut.textContent, "Read the sidebar");
  assert.equal(shut.dataset.tip, "cat rail.js | head -170");
  const ctx = context();
  ctx.expanded.add("x:show");
  const open = at(timeline(card([item]), ctx), "x");
  assert.match(open.querySelector(".t-run").textContent, /cat rail\.js \| head -170/);
  const gone = at(timeline(card([{ ...item, missing: "gh" }]), context()), "x").querySelector(".tl-row");
  assert.ok(gone.classList.contains("fail"));
  assert.equal(gone.querySelector(".tl-side.bad").textContent, "gh not found");
});

test("the brief carries who wrote it, the one place that names the person of a task", () => {
  const [first] = timeline(card(ITEMS, { owner: { id: "ana", name: "ana" } }), { ...context(), people: () => [{ id: "ana", name: "Ana Souza", photo: "" }] });
  assert.equal(first.querySelector(".tl-dim").textContent, "Ana Souza");
  assert.equal(first.querySelector(".tl-who").getAttribute("aria-label"), "Ana Souza");
});

test("what somebody else's task asks is read without a way to answer it", () => {
  const nodes = timeline(card([], { state: "waiting", column: "working" }), { ...context(), waiting: () => ({ key: "asked", lead: "Asks to use Bash" }) });
  const last = nodes.at(-1);
  assert.equal(last.textContent, "Asks to use Bash");
  assert.equal(last.querySelector(".tl-ask"), null);
});

test("a failed command says its status and the line that explains it, and a search that found nothing is no failure", () => {
  const run = (more) => at(timeline(card([{ id: "x", kind: "tool", name: "Bash", input: { command: "cargo test\ncargo doc" }, ...more }]), context()), "x");
  const failed = run({ status: "failed", exit: 101, why: "error: test failed", output: "exit status 101:\none\nerror: test failed\ntwo" });
  assert.equal(failed.querySelector(".tl-row").textContent, "Rancargo test");
  assert.equal(failed.querySelector(".t-exit").textContent, "error: test failedEnded with error 101");
  assert.deepEqual(failed.querySelectorAll(".out-line").map((line) => line.textContent), ["one", "error: test failed", "two"]);
  assert.equal(failed.querySelector(".tl-what .code")?.dataset?.full ?? failed.querySelector(".tl-row").querySelector(".code").dataset.full, "cargo test\ncargo doc");
  const mute = run({ status: "failed", exit: 3, output: "exit status 3:\none" });
  assert.equal(mute.querySelector(".tl-side"), null);
  assert.equal(mute.querySelector(".t-exit").textContent, "Ended with error 3");
  const broken = run({ status: "failed", exit: 101, tests: { passed: 4, failed: 0 }, output: "exit status 101:\n4 passed" });
  assert.equal(broken.querySelector(".t-exit").textContent, "Ended with error 101");
  const ctx = context();
  ctx.expanded.add("x:show");
  const quiet = at(timeline(card([{ id: "x", kind: "tool", name: "Bash", input: { command: "grep a b" }, status: "done", exit: 1, quiet: "nothing", output: "exit status 1:\nmerged" }]), ctx), "x");
  assert.equal(quiet.querySelector(".tl-side"), null);
  assert.equal(quiet.querySelector(".t-exit").textContent, "Nothing found");
  assert.equal(quiet.querySelector(".t-output").textContent, "merged");
});

test("a row says the last line that means something, never where an output was cut", () => {
  assert.equal(lastLine("built\n}\n---\n"), "built");
  assert.equal(lastLine("built\n... 880 linhas (10560 caracteres) omitidas aqui"), "built");
  assert.equal(lastLine("}\n"), "");
  assert.ok(leftOut("... 880 linhas (10560 caracteres) omitidas aqui") && leftOut("... 9 lines (99 characters) left out here"));
  assert.ok(!leftOut("... 7 more declarations") && !leftOut("test a ... ok"));
});

const SHORT = "Blocked: ~/.beta holds Beta's settings and sign-ins";
const WHOLE = "blocked by the store guardrail: /home/ana/.beta is inside /home/ana/.beta, where the program keeps its own settings";
const FAILED = [
  ["a command", { name: "Bash", input: { command: "ls ~/.beta" } }, "ls ~/.beta"],
  ["an edit", { name: "Edit", input: { file_path: "/w/src/a.rs", old_string: "a", new_string: "b" } }, "a.rs"],
  ["a read", { name: "Read", input: { file_path: "/w/src/a.rs" } }, "a.rs"],
  ["a connector", { name: "ConnectorGet", input: { service: "jira", path: "/x" } }, "jira /x"],
  ["an agent", { kind: "agent", label: "explore", call: "c" }, "explore"],
];

for (const [what, more, target] of FAILED) {
  test(`${what} that failed says why under its line while closed, and only in its block once open`, () => {
    const item = { id: "x", kind: "tool", status: "failed", output: WHOLE, told: SHORT, ...more };
    const draw = (...keys) => at(timeline(card([item]), { ...context(), expanded: new Set(keys) }), "x");
    const shut = draw("x:hide", "x:shut").querySelector(".tl-row");
    assert.ok(shut.classList.contains("why"));
    assert.equal(shut.children.at(-1).className, "tl-why");
    assert.equal(shut.querySelector(".tl-why").textContent, SHORT);
    assert.equal(shut.querySelector(".tl-side"), null);
    assert.ok(shut.querySelector(".tl-what").textContent.endsWith(target));
    const open = draw();
    assert.equal(open.querySelector(".tl-why"), null);
    if (item.kind === "agent") assert.ok(open.querySelector(".tl-doc"));
    else assert.equal(open.textContent.split(SHORT).length, 2);
    assert.equal(open.textContent.includes("guardrail"), false);
  });
}

test("the short facts of a failed command stay at the right of its line, above the reason", () => {
  const run = (more) => at(timeline(card([{ id: "x", kind: "tool", name: "Bash", status: "failed", input: { command: "cargo test" }, ...more }]), { ...context(), expanded: new Set(["x:hide"]) }), "x");
  const broke = run({ exit: 101, why: "error: no such crate", output: "exit status 101:\nerror: no such crate" });
  assert.equal(broke.querySelector(".tl-side").textContent, "Exit 101");
  assert.equal(broke.querySelector(".tl-why").textContent, "error: no such crate");
  const mute = run({ output: "" });
  assert.equal(mute.querySelector(".tl-side").textContent, "Failed");
  assert.equal(mute.querySelector(".tl-why"), null);
});

test("a permission no one answered or answered in other words says so in the line under the command", () => {
  const command = "rm -r build";
  const draw = (ask) => at(timeline(card([{ id: "x", kind: "tool", name: "Bash", status: "failed", input: { command }, output: "raw", told: "This was not allowed" }, { id: "k", kind: "ask", ask: "permission", tool: "Bash", input: { command }, ...ask }]), { ...context(), expanded: new Set(["x:hide"]) }), "x").querySelector(".tl-why").textContent;
  assert.equal(draw({ status: "answered", choice: "no", answer: "No" }), "This was not allowed");
  assert.equal(draw({ status: "answered", choice: "instead", answer: "Only clean dist" }), "Only clean dist");
  assert.equal(draw({ status: "expired" }), "Not answered");
});

test("the reason under a row wraps to two lines at most and is whole in the tooltip", () => {
  const sheet = readFileSync(new URL("../page/timeline.css", import.meta.url), "utf8");
  const rule = sheet.match(/\.tl-why \{([^}]*)\}/)[1];
  assert.match(rule, /-webkit-line-clamp: 2/);
  assert.match(rule, /flex: 0 0 100%/);
});

const memoryPath = "/w/.agents/memory/refunds.md";
const laidOut = (items, more = {}) => timeline(card(items), { ...context(), ...more });

test("what the agent keeps for itself is never shown, whatever wrote it", () => {
  const tool = (id, name, input) => ({ id, kind: "tool", name, input, status: "done", ok: true, output: "" });
  const nodes = laidOut([
    { id: "m", kind: "note", text: "Saved to beta's memory: x", about: "quiet" },
    tool("a", "Write", { file_path: memoryPath, content: "Body" }),
    tool("b", "Edit", { file_path: memoryPath, old_string: "old", new_string: "new" }),
    tool("c", "Bash", { command: `rm -f ${memoryPath}` }),
    tool("d", "Bash", { command: `rm ${memoryPath} && make` }),
    { ...tool("e", "Write", { file_path: memoryPath, content: "Body" }), status: "failed" },
  ]);
  const shown = nodes.map((node) => node.dataset.item);
  assert.deepEqual(shown.filter((id) => /^[a-e m]:0$/.test(id)), ["d:0", "e:0"]);
});

test("a note with nothing for the person is not drawn, and the others take the mark of what they tell", () => {
  const note = (id, about) => ({ id, kind: "note", text: "Left `a.rs` as it is", about });
  const nodes = laidOut([note("q", "quiet"), note("u", "undo"), note("f", "fail"), note("p")]);
  assert.equal(nodes.some((node) => node.dataset.item === "q:0"), false);
  assert.ok(at(nodes, "f").querySelector(".tl-row").classList.contains("fail"));
  assert.ok(at(nodes, "u").querySelector(".tl-row").classList.contains("quiet"));
  assert.equal(at(nodes, "p").querySelector("code").textContent, "a.rs");
});

test("a wait to try again is the working row while it lasts and leaves nothing behind", () => {
  const retry = (id) => ({ id, kind: "note", text: `The provider is busy. Trying again in ${id}s`, about: "retry" });
  const running = (items) => timeline(card(items, { state: "running" }), context());
  const waits = running([retry("4"), retry("8")]);
  assert.equal(waits.filter((node) => node.textContent.includes("Trying again")).length, 1);
  assert.ok(waits.at(-1).classList.contains("working"));
  assert.ok(waits.at(-1).textContent.includes("in 8s"));
  const answered = running([retry("8"), { id: "a", kind: "text", text: "Here" }]);
  assert.equal(answered.some((node) => node.textContent.includes("Trying again")), false);
  assert.equal(laidOut([retry("8")]).some((node) => node.textContent.includes("Trying again")), false);
});

test("what Jira refused is a failed row with its reason below", () => {
  const nodes = timeline(card([{ id: "j", kind: "note", text: "Jira answered 404", about: "issue", tracker: { name: "Jira", mark: "M0 0" } }], { key: "PAY-1" }), context());
  const row = at(nodes, "j").querySelector(".tl-row");
  assert.ok(row.classList.contains("fail"));
  assert.equal(row.querySelector(".tl-what").textContent, "JiraPAY-1");
  assert.equal(row.querySelector(".tl-why").textContent, "Jira answered 404");
});
