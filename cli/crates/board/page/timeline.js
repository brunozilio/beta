import { h, split, relative } from "./dom.js";
import { markdown, languageOf } from "./md.js";
import { askedDetail, askedRow, commandLine } from "./asking.js";
import { consoleOutput } from "./dialogs.js";
import { codeCard, copyButton, delta, diffBlock, moreBar } from "./diffblock.js";
import { commentList } from "./comments.js";
import { changeKept, editCard, flip, isEdit, isOpen, openByItself, pathOf, planFile } from "./edits.js";
import { cut, flipKey, opened, outcome, repeated, tallyOf } from "./folding.js";
import { glyph, working } from "./glyphs.js";
import { toggleMenu } from "./menu.js";
import { shownImages } from "./pictures.js";
import { avatar } from "./avatar.js";
import { BRIEF } from "./stages.js";
import { slot } from "./slots.js";
import { planName } from "./planview.js";
import { testsSaid } from "./summary.js";
import { mark as taskMark } from "./taskmarks.js";
import { many, t } from "./words.js";

const HIDDEN = new Set(["ExitPlanMode", "Agent", "Task", "SendMessage"]);
const DONE = {
  Read: () => t("Read|done"),
  Edit: () => t("Edited"),
  Write: () => t("Wrote"),
  Grep: () => t("Searched"),
  Glob: () => t("Searched"),
  Bash: () => t("Ran"),
  REPL: () => t("Ran"),
  Skill: () => t("Skill|tool"),
  WebFetch: () => t("Fetched"),
  WebSearch: () => t("Searched"),
  RepoMap: () => t("Mapped"),
  ServiceMap: () => t("Mapped"),
  NotebookEdit: () => t("Edited"),
};
const VERBS = {
  Read: () => t("Read|tool"),
  Edit: () => t("Edit|tool"),
  Write: () => t("Write|tool"),
  Grep: () => t("Search|tool"),
  Glob: () => t("Find|tool"),
  Bash: () => t("Run|tool"),
  REPL: () => t("Run|tool"),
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
  Skill: "spark",
};
const PER = 42;

let toggled = null;
let moving = null;
let ticking = 0;
const streams = new Map();

const calm = () => Boolean(globalThis.matchMedia?.("(prefers-reduced-motion: reduce)").matches);

function toneOf(item) {
  return item.status === "failed" ? "fail" : "";
}

function side(text, tone = "") {
  return text ? h(`span.tl-side${tone ? `.${tone}` : ""}`, {}, text) : null;
}

function row({ mark, tone = "", lead, name, code, dim, aside, open, moved, onToggle, hint, wraps, controls, focus }) {
  const parts = [
    h(`span.tl-i${tone ? `.${tone}` : ""}`, {}, typeof mark === "string" ? glyph(mark) : mark),
    h("span.tl-what", {}, h("span.tl-lead", {}, lead), name ? h("span.tl-name", {}, name) : null, code ? h("span.code", {}, code) : null, dim ? h("span.tl-dim", {}, dim) : null),
    aside || null,
    onToggle ? h(`span.tl-caret${open ? ".open" : ""}${moved ? ".moved" : ""}`, {}, glyph("chevron", 12)) : null,
  ];
  const look = `.tl-row${tone ? `.${tone}` : ""}${wraps ? ".wraps" : ""}`;
  if (!onToggle) return h(`div${look}`, { title: hint }, parts);
  return h(`button${look}`, { type: "button", title: hint, "aria-expanded": String(Boolean(open)), "aria-controls": open || moved ? controls : null, "data-focus": focus, onclick: onToggle }, parts);
}

function step(...children) {
  return h("div.tl-step", {}, ...children);
}

function entry(ctx, item, props, body) {
  const open = opened(item, ctx.expanded);
  const key = flipKey(item);
  const moved = moving === key;
  const id = `fold-${item.id}`;
  const turn = () => {
    toggled = key;
    ctx.toggle(key);
  };
  const fold = open || moved ? h(`div.fold${moved ? (open ? ".opening" : ".closing") : ""}`, { id }, h("div.fold-in", {}, body())) : null;
  return step(row({ ...props, open, moved, controls: id, focus: key, onToggle: turn }), fold);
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

function planEdit(item, ctx, verb) {
  const change = changeKept(item, ctx.expanded);
  const shown = relative(pathOf(item), ctx.root);
  const body = () =>
    codeCard({
      className: "inset",
      label: h("span.code", {}, shown),
      copy: String((item.name === "Edit" ? item.input.new_string : item.input.content) ?? ""),
      body: diffBlock({ rows: change.rows, language: languageOf(shown), open: ctx.expanded.has(item.id), onToggle: () => ctx.toggle(item.id), onOpen: () => ctx.openPlan?.(), openLabel: t("Open plan") }),
    });
  return entry(ctx, item, { mark: GLYPHS[item.name], lead: verb, code: split(shown).base, hint: shown, aside: delta(change.added, change.removed) }, body);
}

function edit(item, ctx, verb) {
  if (planFile(item)) return planEdit(item, ctx, verb);
  const open = isOpen(item.id, ctx.expanded, ctx.own);
  const turn = () => {
    toggled = item.id;
    flip(item.id, open, ctx);
  };
  if (open) {
    const node = step(editCard(item, ctx, { verb, onFold: turn, opening: moving === item.id }));
    node.classList.add("tl-edit");
    return node;
  }
  const shown = relative(pathOf(item), ctx.root);
  const change = changeKept(item, ctx.expanded);
  const aside = item.status === "failed" ? side(outcome(item).text, "bad") : delta(change.added, change.removed);
  return step(row({ mark: GLYPHS[item.name], tone: toneOf(item), lead: verb, code: split(shown).base, hint: shown, aside, onToggle: turn, focus: `edit:${item.id}` }));
}

function command(item, ctx, verb) {
  const input = item.input || {};
  const repl = item.name === "REPL";
  const text = String((repl ? input.code : input.command) ?? "");
  const said = item.tests && item.status !== "running" ? testsSaid(item.tests) : outcome(item);
  const body = () => codeCard({ className: "inset", label: item.name.toLowerCase(), copy: String(item.output ?? "").trim() || text, body: h("div.t-run", {}, commandLine(text, repl ? "›" : "$"), output(item, ctx)) });
  return entry(ctx, item, { mark: item.tests ? taskMark("flask") : "terminal", tone: toneOf(item), lead: verb, code: text.split("\n")[0], hint: input.description || text, aside: side(said.text, said.tone) }, body);
}

function label(item, shown) {
  const list = Array.isArray(item.input?.todos) ? item.input.todos : [];
  const now = list.find((todo) => todo.status === "in_progress");
  const name = now ? now.content || now.activeForm || "" : "";
  if (!name || name === shown.label) return null;
  shown.label = name;
  return h("div.tl-step.tl-mark", {}, h("div.tl-label", {}, name));
}

function other(item, ctx, verb) {
  const input = item.input || {};
  const what = String(input.pattern || input.query || input.url || input.skill || input.name || input.path || input.file_path || "").slice(0, 120);
  const where = input.path && input.pattern ? relative(input.path, ctx.root) : "";
  const props = { mark: GLYPHS[item.name] || "tool", tone: toneOf(item), lead: verb, code: what, dim: where, aside: item.status === "failed" ? side(t("Failed|state"), "bad") : null };
  if (!String(item.output ?? "").trim()) return step(row(props));
  return entry(ctx, item, props, () => codeCard({ className: "inset", label: item.name.toLowerCase(), copy: String(item.output), body: output(item, ctx) }));
}

function tool(item, ctx, shown) {
  const input = item.input || {};
  const undone = item.status === "running" || (item.status === "failed" && isEdit(item));
  const verb = ((undone ? VERBS : DONE)[item.name] || VERBS[item.name])?.() ?? item.name;
  if (item.status === "running" && ctx.asking === item.name) {
    if (ctx.held) return null;
    const target = pathOf(item) ? split(relative(pathOf(item), ctx.root)).base : input.description || String(input.command ?? "").split("\n")[0];
    return step(row({ mark: "wait", tone: "wait", lead: verb, code: target }));
  }
  if (item.name === "Read") return step(row({ mark: "doc", tone: "quiet", lead: verb, code: fileName(String(input.file_path ?? ""), ctx) }));
  if (isEdit(item)) return edit(item, ctx, verb);
  if (item.name === "Bash" || item.name === "REPL") return command(item, ctx, verb);
  if (item.name === "TodoWrite") return label(item, shown);
  return other(item, ctx, verb);
}

function agent(item, ctx) {
  const status = item.status === "running" ? t("Working…") : item.status === "failed" ? t("Failed|state") : t("Finished");
  const props = { mark: item.status === "running" ? working() : "spark", tone: toneOf(item), lead: t("Agent"), name: item.label, aside: side(status, item.status === "failed" ? "bad" : "") };
  if (!item.output) return step(row(props));
  return entry(ctx, item, props, () => h("div.tl-doc.inset.prose", { html: markdown(item.output) }));
}

function planText(item, card, pending) {
  return slot("plan", { card, item, pending }) || h("div.prose", { html: markdown(item.plan) });
}

function plan(item, items, index, card, ctx, before) {
  const after = items.slice(index + 1);
  const nextPlan = after.findIndex((each) => each.kind === "plan");
  const verdict = (nextPlan < 0 ? after : after.slice(0, nextPlan)).find((each) => each.kind === "verdict");
  if (!verdict && nextPlan < 0 && card.planState === "pending")
    return step(
      row({ mark: "wait", tone: "wait", lead: t("Plan ready") }),
      h("div.prop-card.inset", {}, h("header", {}, h("span.codecard-label", {}, t("Plan"), h("span.pv-name", {}, planName(item))), h("span.codecard-tools", {}, copyButton(item.plan))), h("div.prop-body", {}, planText(item, card, true))),
    );
  const status = verdict ? "" : nextPlan >= 0 ? t("Revised") : "";
  const body = () =>
    h(
      "div.tl-doc.inset",
      {},
      planText(item, card, false),
      verdict?.comments?.length ? h("div.comments-box", {}, h("h4", {}, t("Comments ({})", verdict.comments.length)), commentList(verdict.comments)) : null,
      h("div.snippet-foot", {}, before.length ? history(before, ctx, item) : null, h("button.link", { type: "button", onclick: () => ctx.openPlan?.() }, t("Open plan"))),
      before.length && ctx.expanded.has(`${item.id}:history`) ? h("div.tl-history", {}, before) : null,
    );
  return entry(ctx, item, { mark: "list", tone: verdict && !verdict.approved ? "quiet" : "", lead: t("Plan"), name: planName(item), aside: side(status) }, body);
}

function history(before, ctx, item) {
  const key = `${item.id}:history`;
  const open = ctx.expanded.has(key);
  const steps = before.filter((node) => node.classList.contains("tl-step")).length;
  return h("button.link", { type: "button", "aria-expanded": String(open), onclick: () => ctx.toggle(key) }, open ? t("Hide how it was planned") : many("How it was planned · {} step", "How it was planned · {} steps", steps));
}

function judgedBy(item, ctx) {
  const by = item.by?.name ? avatar(item.by, { tag: "span.avatar.tl-who", people: ctx.people?.() || [], label: true }) : null;
  if (!item.approved) return step(row({ mark: "list", tone: "quiet", lead: item.edited ? t("Kept planning with changes") : t("Kept planning"), dim: item.said || "", aside: by }));
  return step(row({ mark: "check", lead: item.edited ? t("Approved with changes") : t("Approved"), aside: by }));
}

function brief(card, ctx) {
  const by = card.author?.name ? avatar(card.author, { tag: "span.avatar.tl-who", people: ctx.people?.() || [], label: true }) : null;
  const body = () => slot("brief", { card, draft: false }) || h("div.tl-doc.inset.prose", { html: markdown(card.description || card.title || "") });
  const node = entry(ctx, { id: BRIEF, status: "done" }, { mark: "doc", lead: t("Brief"), aside: by }, body);
  node.dataset.item = BRIEF;
  return node;
}

function draft(card, ctx) {
  const start = ctx.start?.(card);
  const node = step(
    row({ mark: "wait", tone: "wait", lead: t("Draft") }),
    h(
      "section.tl-ask.inset",
      { "aria-label": t("Brief") },
      slot("brief", { card, draft: true }) || h("div.tl-doc.prose", { html: markdown(card.description || card.title || "") }),
      start ? h("div.actions", {}, h("button.btn.primary", { type: "button", disabled: start.disabled, onclick: start.run }, t("Start planning"), h("kbd", {}, "↵"))) : null,
    ),
  );
  node.dataset.item = BRIEF;
  return node;
}

function failed(card, ctx) {
  if (card.state !== "failed" || !ctx.retry) return null;
  if (ctx.halted) return h("div.tl-halt", {}, row({ mark: "cross", tone: "quiet", lead: t("Stopped|state") }));
  return h(
    "div.actions.tl-fail-acts",
    {},
    h("button.btn.primary", { type: "button", onclick: ctx.retry }, t("Retry"), h("kbd", {}, "↵")),
    h("button.say.no", { type: "button", onclick: ctx.halt }, glyph("cross"), t("Stop")),
  );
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

function upto(pieces, count) {
  let left = count;
  const out = [];
  for (const piece of pieces) {
    if (piece.trim() && left-- <= 0) break;
    out.push(piece);
  }
  return out.join("").trimEnd();
}

function advance(id) {
  const kept = streams.get(id);
  const nodes = document.querySelectorAll(`[data-stream="${id}"]`);
  if (!kept || !nodes.length || kept.shown >= kept.total) {
    clearInterval(kept?.timer);
    if (kept) kept.timer = 0;
    return;
  }
  kept.shown += Math.max(1, Math.ceil((kept.total - kept.shown) / 12));
  for (const node of nodes) node.textContent = upto(kept.pieces, kept.shown);
}

function streamed(item) {
  const pieces = String(item.text ?? "").trim().split(/(\s+)/);
  const total = pieces.filter((piece) => piece.trim()).length;
  const kept = streams.get(item.id) || { shown: total, timer: 0 };
  streams.set(item.id, kept);
  Object.assign(kept, { pieces, total });
  if (calm()) kept.shown = total;
  if (kept.shown < total && !kept.timer) kept.timer = setInterval(() => advance(item.id), PER);
  return upto(pieces, kept.shown);
}

function thought(item, card, ctx) {
  if (item.status === "running" && card.state === "running") return step(row({ mark: working(), tone: "thinking", lead: t("Thinking...") }), h("div.fold.live", {}, h("div.fold-in", {}, h("div.thought-text.inset", { "data-stream": item.id }, streamed(item)))));
  streams.delete(item.id);
  return entry(ctx, item, { mark: "think", tone: "quiet", lead: t("Thought"), dim: item.took ? took(item.took) : "" }, () => musing(item.text));
}

function answer(item, tally) {
  return h("div.tl-step.tl-say.final", {}, h("div.prose.tl-prose", { html: markdown(item.text) }), copyButton(item.text), tally ? h("p.tl-tally", {}, tally) : null);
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

function decided(items) {
  let verdict = -1;
  for (let index = items.length - 1; index >= 0 && verdict < 0; index -= 1) if (items[index].kind === "verdict" && items[index].approved) verdict = index;
  for (let index = verdict - 1; index > 0; index -= 1) if (items[index].kind === "plan") return index;
  return -1;
}

function lay(card, ctx, to, planned) {
  const items = card.items;
  const shown = { label: "" };
  const hasAgents = items.some((item) => item.kind === "agent");
  const lastError = items.findLastIndex((item) => item.kind === "error");
  function made(item, index) {
    switch (item.kind) {
      case "user": {
        const bubble = h("div.bubble", {}, item.text, shownImages(card, item.images, !item.text), item.checkpoint && ctx.rewindTo ? rewinder(item, ctx) : null);
        return item.by?.name ? h("div.bubble-row", {}, avatar(item.by, { tag: "span.avatar", people: ctx.people?.() || [], label: true }), bubble) : bubble;
      }
      case "thought":
        return thought(item, card, ctx);
      case "text":
        if (repeated(items, index)) return null;
        return h(`div.tl-step.tl-say${card.state === "running" && index === items.length - 1 ? ".live" : ""}`, {}, h("div.prose.tl-prose", { html: markdown(item.text) }));
      case "tool":
        return HIDDEN.has(item.name) && !(item.name === "Agent" && !hasAgents) ? null : tool(item, ctx, shown);
      case "agent":
        return agent(item, ctx);
      case "plan":
        return plan(item, items, index, card, ctx, index === planned ? joined(lay(card, ctx, planned, -1)) : []);
      case "verdict":
        return items.slice(0, index).some((each) => each.kind === "plan") ? judgedBy(item, ctx) : h("div.bubble", {}, item.said);
      case "result":
        return answer(item, tallyOf(items, index));
      case "ask":
        return item.status === "pending" || item.ask === "review" ? null : asked(item, ctx);
      case "pull":
        return slot("pull", { item, ctx });
      case "note":
        return step(row({ mark: "info", tone: "quiet", lead: item.text, wraps: true }));
      case "console":
        return tallyOf(items, index + 1) ? null : consoleOutput(item);
      case "error":
        return step(row({ mark: "fail", tone: "fail", lead: t("Failed|state") }), h("pre.tl-error.inset", {}, item.text), index === lastError ? failed(card, ctx) : null);
      default:
        return null;
    }
  }
  const nodes = [];
  items.slice(0, to).forEach((item, index) => {
    if (planned > 0 && index < planned) return;
    const node = made(item, index);
    if (!node) return;
    node.dataset.item ||= `${item.id}:0`;
    nodes.push(node);
  });
  return nodes;
}

export function timeline(card, ctx) {
  moving = toggled;
  toggled = null;
  const items = card.items;
  const waiting = items.find((item) => item.kind === "ask" && item.status === "pending" && item.ask === "permission");
  ctx.asking = waiting?.tool || "";
  ctx.own = openByItself(items, ctx.near?.());
  const held = ctx.plain ? null : ctx.waiting?.(card) || null;
  ctx.held = Boolean(held);
  if (!ctx.plain && card.column === "backlog" && !items.length && card.state !== "running") return entering(card, [draft(card, ctx)]);
  const nodes = lay(card, ctx, items.length, ctx.plain ? -1 : decided(items));
  if (!ctx.plain) nodes.unshift(brief(card, ctx));
  if (!ctx.plain) nodes.push(...[slot("ready", { card, ctx })].filter(Boolean));
  if (card.state === "failed" && ctx.retry && !items.some((item) => item.kind === "error")) nodes.push(step(row({ mark: "fail", tone: "fail", lead: t("Failed|state") }), failed(card, ctx)));
  if (held) nodes.push(waitingRow(held));
  const pondering = items[items.length - 1]?.kind === "thought" && items[items.length - 1].status === "running";
  if (card.state === "running" && !pondering && !held) nodes.push(workingRow(card));
  return entering(card, joined(nodes));
}

function waitingRow(held) {
  const node = step(row({ mark: "wait", tone: "wait", lead: t("Waiting on you") }), h("div.tl-ask.inset", {}, held.body));
  node.dataset.item = held.key || "waiting";
  return node;
}

function joined(nodes) {
  let previous = null;
  for (const node of nodes) {
    const steps = node.classList.contains("tl-step");
    node.classList.remove("joined", "links");
    if (steps && previous) {
      node.classList.add("joined");
      previous.classList.add("links");
    }
    previous = steps ? node : null;
  }
  return [...nodes];
}
