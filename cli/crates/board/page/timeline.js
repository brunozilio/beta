import { h, icon, split, relative } from "./dom.js";
import { markdown, languageOf } from "./md.js";
import { askedDetail, askedRow, commandLine } from "./asking.js";
import { consoleOutput } from "./dialogs.js";
import { codeCard, copyButton, delta, diffBlock, moreBar } from "./diffblock.js";
import { commentList } from "./comments.js";
import { cut, flipKey, opened, outcome, repeated, tallyOf } from "./folding.js";
import { glyph, working } from "./glyphs.js";
import { toggleMenu } from "./menu.js";
import { shownImages } from "./pictures.js";
import { avatar } from "./avatar.js";
import { many, money, t } from "./words.js";

const HIDDEN = new Set(["ExitPlanMode", "Agent", "Task", "SendMessage"]);
const VERBS = {
  Read: () => t("Read|tool"),
  Edit: () => t("Edit|tool"),
  Write: () => t("Write|tool"),
  Grep: () => t("Search|tool"),
  Glob: () => t("Find|tool"),
  Bash: () => t("Run|tool"),
  REPL: () => t("Run|tool"),
  TodoWrite: () => t("Update|tool"),
  Skill: () => t("Skill|tool"),
  WebFetch: () => t("Fetch|tool"),
  WebSearch: () => t("Search|tool"),
  RepoMap: () => t("Map|tool"),
  ServiceMap: () => t("Map|tool"),
  NotebookEdit: () => t("Edit|tool"),
};
const GLYPHS = {
  Read: "doc",
  Edit: "pencil",
  MultiEdit: "pencil",
  NotebookEdit: "pencil",
  Write: "added",
  Bash: "terminal",
  REPL: "terminal",
  Grep: "search",
  Glob: "search",
  WebSearch: "search",
  RepoMap: "search",
  ServiceMap: "search",
  WebFetch: "out",
  TodoWrite: "todo",
  Skill: "spark",
};

let toggled = null;
let moving = null;
let ticking = 0;

function toneOf(item) {
  return item.status === "failed" ? "fail" : "";
}

function side(text, tone = "") {
  return text ? h(`span.tl-side${tone ? `.${tone}` : ""}`, {}, text) : null;
}

function row({ mark, tone = "", lead, name, code, dim, aside, open, moved, onToggle, hint, wraps, controls }) {
  const parts = [
    h(`span.tl-i${tone ? `.${tone}` : ""}`, {}, typeof mark === "string" ? glyph(mark) : mark),
    h("span.tl-what", {}, h("span.tl-lead", {}, lead), name ? h("span.tl-name", {}, name) : null, code ? h("span.code", {}, code) : null, dim ? h("span.tl-dim", {}, dim) : null),
    aside || null,
    onToggle ? h(`span.tl-caret${open ? ".open" : ""}${moved ? ".moved" : ""}`, {}, glyph("chevron", 12)) : null,
  ];
  const look = `.tl-row${tone ? `.${tone}` : ""}${wraps ? ".wraps" : ""}`;
  if (!onToggle) return h(`div${look}`, { title: hint }, parts);
  return h(`button${look}`, { type: "button", title: hint, "aria-expanded": String(Boolean(open)), "aria-controls": open || moved ? controls : null, onclick: onToggle }, parts);
}

function step(...children) {
  return h("div.tl-step", {}, ...children);
}

function entry(ctx, item, props, body) {
  const open = opened(item, ctx.expanded);
  const key = flipKey(item);
  const moved = moving === key;
  const id = `fold-${item.id}`;
  const flip = () => {
    toggled = key;
    ctx.toggle(key);
  };
  const fold = open || moved ? h(`div.fold${moved ? (open ? ".opening" : ".closing") : ""}`, { id }, h("div.fold-in", {}, body())) : null;
  return step(row({ ...props, open, moved, controls: id, onToggle: flip }), fold);
}

function fileName(path, ctx) {
  const shown = relative(path, ctx.root);
  return h("button.tl-file", { type: "button", title: shown, onclick: () => ctx.openFile?.(shown) }, split(shown).base);
}

function outputLines(lines) {
  return lines.map((line) => h("div.out-line", {}, line || " "));
}

function output(item, ctx) {
  const text = String(item.output ?? "").replace(/\n+$/, "");
  const lines = text ? text.split("\n") : [];
  const more = ctx.expanded.has(item.id);
  const { head, hidden, tail } = cut(lines, more);
  if (!lines.length) return null;
  return h(
    "div.t-output",
    {},
    outputLines(head),
    hidden ? moreBar(many("{} more line", "{} more lines", hidden), () => ctx.toggle(item.id)) : null,
    outputLines(tail),
    more && cut(lines, false).hidden ? moreBar(t("Show less"), () => ctx.toggle(item.id), true) : null,
  );
}

function edit(item, ctx, verb) {
  const input = item.input || {};
  const path = String(input.file_path ?? "");
  const shown = relative(path, ctx.root);
  const removed = item.name === "Edit" ? String(input.old_string ?? "").split("\n") : [];
  const added = String((item.name === "Edit" ? input.new_string : input.content) ?? "").replace(/\n$/, "").split("\n");
  const plan = path.includes(".agents/plans/");
  const body = () =>
    codeCard({
      className: "inset",
      label: h("span.code", {}, shown),
      copy: added.join("\n"),
      body: diffBlock({
        removed,
        added,
        place: item.place,
        language: languageOf(path),
        open: ctx.expanded.has(item.id),
        onToggle: () => ctx.toggle(item.id),
        onOpen: plan ? () => ctx.openPlan?.() : () => ctx.openFile?.(path),
        openLabel: plan ? t("Open plan") : item.name === "Write" ? t("Open in editor") : t("Open diff"),
      }),
    });
  return entry(ctx, item, { mark: GLYPHS[item.name], tone: toneOf(item), lead: verb, code: split(shown).base, hint: shown, aside: delta(added.length, removed.length) }, body);
}

function command(item, ctx, verb) {
  const input = item.input || {};
  const repl = item.name === "REPL";
  const text = String((repl ? input.code : input.command) ?? "");
  const said = outcome(item);
  const body = () => codeCard({ className: "inset", label: item.name.toLowerCase(), copy: String(item.output ?? "").trim() || text, body: h("div.t-run", {}, commandLine(text, repl ? "›" : "$"), output(item, ctx)) });
  return entry(ctx, item, { mark: "terminal", tone: toneOf(item), lead: verb, code: text.split("\n")[0], hint: input.description || text, aside: side(said.text, said.tone) }, body);
}

function todos(item, ctx) {
  const list = Array.isArray(item.input?.todos) ? item.input.todos : [];
  const done = list.filter((todo) => todo.status === "completed").length;
  const mark = (todo) => (todo.status === "completed" ? glyph("done") : todo.status === "in_progress" ? h("span.todo-now", {}, glyph("wait")) : glyph("box"));
  const body = () => h("ul.tl-doc.todos.inset", {}, list.map((todo) => h(`li${todo.status === "completed" ? ".done" : ""}`, {}, h("span.doc-box", {}, mark(todo)), h("span.doc-text", {}, todo.content || todo.activeForm || ""))));
  return entry(ctx, item, { mark: "todo", tone: toneOf(item), lead: t("Update|tool"), name: t("Todos"), aside: side(`${done}/${list.length}`) }, body);
}

function other(item, ctx, verb) {
  const input = item.input || {};
  const what = String(input.pattern || input.query || input.url || input.skill || input.name || input.path || input.file_path || "").slice(0, 120);
  const where = input.path && input.pattern ? relative(input.path, ctx.root) : "";
  const props = { mark: GLYPHS[item.name] || "tool", tone: toneOf(item), lead: verb, code: what, dim: where, aside: item.status === "failed" ? side(t("Failed|state"), "bad") : null };
  if (!String(item.output ?? "").trim()) return step(row(props));
  return entry(ctx, item, props, () => codeCard({ className: "inset", label: item.name.toLowerCase(), copy: String(item.output), body: output(item, ctx) }));
}

function tool(item, ctx) {
  const input = item.input || {};
  const verb = VERBS[item.name]?.() ?? item.name;
  if (item.status === "running" && ctx.asking === item.name) {
    const target = input.file_path ? split(relative(input.file_path, ctx.root)).base : input.description || String(input.command ?? "").split("\n")[0];
    return step(row({ mark: "wait", tone: "wait", lead: verb, code: target }));
  }
  if (item.name === "Read") return step(row({ mark: "doc", tone: "quiet", lead: verb, code: fileName(String(input.file_path ?? ""), ctx) }));
  if (item.name === "Edit" || item.name === "Write") return edit(item, ctx, verb);
  if (item.name === "Bash" || item.name === "REPL") return command(item, ctx, verb);
  if (item.name === "TodoWrite") return todos(item, ctx);
  return other(item, ctx, verb);
}

function agent(item, ctx) {
  const status = item.status === "running" ? t("Working…") : item.status === "failed" ? t("Failed|state") : t("Finished");
  const props = { mark: item.status === "running" ? working() : "spark", tone: toneOf(item), lead: t("Agent"), name: item.label, aside: side(status, item.status === "failed" ? "bad" : "") };
  if (!item.output) return step(row(props));
  return entry(ctx, item, props, () => h("div.tl-doc.inset.prose", { html: markdown(item.output) }));
}

function planTitle(plan) {
  const found = String(plan).match(/^#\s+(.+)$/m);
  return found ? found[1].trim() : t("Plan");
}

function plan(item, items, index, card, ctx) {
  const after = items.slice(index + 1);
  const nextPlan = after.findIndex((each) => each.kind === "plan");
  const verdict = (nextPlan < 0 ? after : after.slice(0, nextPlan)).find((each) => each.kind === "verdict");
  const title = planTitle(item.plan);
  if (!verdict && nextPlan < 0 && card.planState === "pending")
    return step(
      row({ mark: "wait", tone: "wait", lead: t("Plan"), name: title }),
      h("div.prop-card.inset", {}, h("header", {}, h("span.codecard-label", {}, t("Plan")), h("span.codecard-tools", {}, copyButton(item.plan))), h("div.prose.prop-body", { html: markdown(item.plan) })),
    );
  const status = verdict ? (verdict.approved ? t("Approved") : t("Kept planning")) : nextPlan >= 0 ? t("Revised") : "";
  const body = () =>
    h(
      "div.tl-doc.inset",
      {},
      h("div.prose", { html: markdown(item.plan) }),
      verdict?.comments?.length ? h("div.comments-box", {}, h("h4", {}, t("Comments ({})", verdict.comments.length)), commentList(verdict.comments)) : null,
      h("div.snippet-foot", {}, h("button.link", { type: "button", onclick: () => ctx.openPlan?.() }, t("Open plan"))),
    );
  return entry(ctx, item, { mark: "list", tone: verdict && !verdict.approved ? "quiet" : "", lead: t("Plan"), name: title, aside: side(status) }, body);
}

function asked(item, ctx) {
  const found = askedRow(item, ctx.root);
  if (!found) return null;
  const props = { mark: found.glyph, tone: found.tone, lead: found.lead, code: found.code, dim: found.dim };
  if (item.ask !== "question") return step(row(props));
  return entry(ctx, item, props, () => askedDetail(item));
}

function took(ms) {
  const seconds = Math.max(1, Math.round(Number(ms) / 1000));
  return seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`;
}

function musing(text) {
  const parts = String(text ?? "").trim().split(/\n\s*\n/);
  return h("div.thought-text.inset", {}, parts.map((part) => h("p", {}, part)));
}

function thought(item, card, ctx) {
  if (item.status === "running" && card.state === "running") return step(row({ mark: working(), tone: "thinking", lead: t("Thinking...") }), h("div.fold.live", {}, h("div.fold-in", {}, musing(item.text))));
  return entry(ctx, item, { mark: "think", tone: "quiet", lead: t("Thought"), dim: item.took ? took(item.took) : "" }, () => musing(item.text));
}

function lasted(item) {
  const seconds = Math.round(item.duration / 1000);
  return seconds ? (seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`) : "";
}

function answer(item, ctx, tally) {
  return h(
    "div.tl-step.tl-say.final",
    {},
    h("div.prose.tl-prose", { html: markdown(item.text) }),
    h(
      "div.tl-acts",
      {},
      copyButton(item.text),
      ctx.focus ? h("button.icon-btn", { type: "button", "data-tip": t("Ask a follow-up"), "data-side": "top", "aria-label": t("Ask a follow-up"), onclick: () => ctx.focus() }, glyph("reply")) : null,
      h("span.meta", {}, tally || [lasted(item), item.cost ? money(item.cost) : ""].filter(Boolean).join(" · ")),
    ),
  );
}

function elapsed(since) {
  const seconds = Math.max(0, Math.floor((Date.now() - since) / 1000));
  return seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`;
}

function tick() {
  for (const each of document.querySelectorAll(".since[data-since]")) each.textContent = elapsed(Number(each.dataset.since));
}

const shown = new Map();

function rewinder(item, ctx) {
  const button = h(
    "button.icon-btn",
    {
      type: "button",
      "data-tip": t("Rewind"),
      "aria-label": t("Rewind"),
      "aria-haspopup": "menu",
      "aria-expanded": "false",
      onclick: (event) => {
        event.stopPropagation();
        toggleMenu({ anchor: button, label: t("Rewind"), groups: [{ items: [{ label: t("Rewind code to here"), icon: "undo", run: () => ctx.rewindTo(item) }] }] });
      },
    },
    glyph("undo"),
  );
  return h("div.bubble-act", {}, button);
}

function entering(card, nodes) {
  const before = shown.get(card.id);
  const now = new Set();
  for (const node of nodes) {
    const key = node.dataset.item;
    if (!key) continue;
    now.add(key);
    if (before && !before.has(key)) node.classList.add("enter");
  }
  shown.set(card.id, now);
  return nodes;
}

function workingRow(card) {
  const last = card.items[card.items.length - 1];
  const busy = last?.kind === "tool" || last?.kind === "agent";
  if (busy && card.startedAt && !ticking) ticking = setInterval(tick, 1000);
  const since = busy && card.startedAt ? h("span.tl-side.since", { "data-since": String(card.startedAt) }, elapsed(card.startedAt)) : null;
  return h("div.tl-step.working", {}, row({ mark: working(), tone: "thinking", lead: busy ? t("Working...") : t("Thinking..."), aside: since }));
}

export function timeline(card, ctx) {
  moving = toggled;
  toggled = null;
  const nodes = [];
  const items = card.items;
  const waiting = items.find((item) => item.kind === "ask" && item.status === "pending" && item.ask === "permission");
  ctx.asking = waiting?.tool || "";
  const hasAgents = items.some((item) => item.kind === "agent");
  const chips = [card.key ? h("span.ref-chip", {}, icon(card.source === "local" ? "lines" : "issue"), card.key) : null, ctx.projectName?.() ? h("span.ref-chip", {}, icon("repo"), ctx.projectName()) : null].filter(Boolean);
  const refs = chips.length ? h("div.refs", {}, chips) : null;
  const opener = items.find((item) => item.kind !== "note");
  if (opener?.kind !== "user" && !ctx.plain) nodes.push(h("div.bubble", {}, refs, card.title, shownImages(card, card.images)));
  let previous = null;
  function push(node) {
    if (!node) return;
    if (node.classList.contains("tl-step")) {
      if (previous) {
        node.classList.add("joined");
        previous.classList.add("links");
      }
      previous = node;
    } else previous = null;
    nodes.push(node);
  }
  function made(item, index) {
    switch (item.kind) {
      case "user": {
        const bubble = h("div.bubble", {}, item === opener && !ctx.plain ? refs : null, item.text, shownImages(card, item.images, !item.text), item.checkpoint && ctx.rewindTo ? rewinder(item, ctx) : null);
        return item.by?.name ? h("div.bubble-row", {}, avatar(item.by, { tag: "span.avatar", people: ctx.people?.() || [], label: true }), bubble) : bubble;
      }
      case "thought":
        return thought(item, card, ctx);
      case "text":
        if (repeated(items, index)) return null;
        return h(`div.tl-step.tl-say${card.state === "running" && index === items.length - 1 ? ".live" : ""}`, {}, h("div.prose.tl-prose", { html: markdown(item.text) }));
      case "tool":
        return HIDDEN.has(item.name) && !(item.name === "Agent" && !hasAgents) ? null : tool(item, ctx);
      case "agent":
        return agent(item, ctx);
      case "plan":
        return plan(item, items, index, card, ctx);
      case "verdict":
        return items.slice(0, index).some((each) => each.kind === "plan") ? null : h("div.bubble", {}, item.said);
      case "result":
        return answer(item, ctx, tallyOf(items, index));
      case "ask":
        return item.status === "pending" || item.ask === "review" ? null : asked(item, ctx);
      case "note":
        return step(row({ mark: "info", tone: "quiet", lead: item.text, wraps: true }));
      case "console":
        return tallyOf(items, index + 1) ? null : consoleOutput(item);
      case "error":
        return step(row({ mark: "fail", tone: "fail", lead: t("Failed|state") }), h("pre.tl-error.inset", {}, item.text));
      default:
        return null;
    }
  }
  items.forEach((item, index) => {
    const node = made(item, index);
    if (!node) return;
    node.dataset.item ||= `${item.id}:0`;
    push(node);
  });
  const pondering = items[items.length - 1]?.kind === "thought" && items[items.length - 1].status === "running";
  if (card.state === "running" && !pondering) push(workingRow(card));
  return entering(card, nodes);
}

export { planTitle };
