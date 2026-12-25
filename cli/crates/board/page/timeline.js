import { frontable, placeSaid, queued } from "./lanes.js";
import { ago, h, icon, split, relative } from "./dom.js";
import { made as makes } from "./made.js";
import { markdown, languageOf } from "./md.js";
import { jobOf } from "./apart.js";
import { jobKey, jobsOf, knownBy, printedExit } from "./background.js";
import { place } from "./kept.js";
import { askedDetail, askedRow, commandLine } from "./asking.js";
import { consoleOutput } from "./dialogs.js";
import { codeCard, copyButton, delta, diffBlock, moreBar } from "./diffblock.js";
import { commentList } from "./comments.js";
import { changeKept, editCard, flip, isEdit, isOpen, openByItself, pathOf, planFile } from "./edits.js";
import { explored, isLive, runsOf, stepsIn, targetOf } from "./explored.js";
import { cut, cutShort, endOf, flipKey, interrupted, lastLine, leftOut, linesOf, opened, outcome, repeated, saidBefore, tallyOf, toldOf } from "./folding.js";
import { glyph, working } from "./glyphs.js";
import { brandName, markOf } from "./logos.js";
import { coded, remembers } from "./memory.js";
import { toggleMenu } from "./menu.js";
import { shownImages } from "./pictures.js";
import { avatar, personOf } from "./avatar.js";
import { BRIEF } from "./stages.js";
import { fileLine, files, namesOf, stretchesOf } from "./filed.js";
import { verdict } from "./exits.js";
import { fixNow } from "./pulls.js";
import { failActs, failedLead } from "./failacts.js";
import { failingOf } from "./failing.js";
import { needed } from "./reason.js";
import { slot } from "./slots.js";
import { detailOf, permitted, refused, spoken, within, wordsOf } from "./permitted.js";
import { planDoc } from "./plandoc.js";
import { planName } from "./planview.js";
import { broke, testsSaid } from "./summary.js";
import { mark as taskMark } from "./taskmarks.js";
import { unsentRow } from "./unsent.js";
import { GLYPHS, labelOf, verbOf } from "./verbs.js";
import { handStopped } from "./waiting.js";
import { many, t } from "./words.js";

const HIDDEN = new Set(["ExitPlanMode", "Agent", "Task", "SendMessage"]);
const COMMANDS = new Set(["Bash", "REPL", "Monitor"]);
const PER = 42;
const NOTES = { branch: "branch", undo: "undo", new: "added", fail: "fail", done: "check", message: "message", agent: "agent", link: "out", shield: "shield", worker: "terminal" };
const UNDRAWN = new Set(["quiet", "retry"]);

const retrying = (items) => (items.at(-1)?.about === "retry" ? items.at(-1) : null);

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

function row({ mark, tone = "", lead, name, code, full, dim, count, aside, fault, open, moved, onToggle, hint, wraps, controls, focus, leads }) {
  const why = fault?.why && !open ? h("span.tl-why", {}, fault.why) : null;
  const parts = [
    h(`span.tl-i${tone ? `.${tone}` : ""}`, {}, typeof mark === "string" ? glyph(mark) : mark),
    h("span.tl-what", {}, lead ? h("span.tl-lead", {}, lead) : null, name ? h("span.tl-name", {}, name) : null, code ? h("span.code", { "data-full": full && full !== code ? full : null }, code) : null, dim ? h("span.tl-dim", {}, dim) : null),
    aside || (fault && !(open && fault.within) ? side(fault.text, fault.tone) : null) || (count ? h("span.tl-side.count", {}, count) : null),
    onToggle ? h(`span.tl-caret${open ? ".open" : ""}${moved ? ".moved" : ""}`, {}, glyph("chevron", 12)) : null,
    why,
  ];
  const tip = hint && hint !== code ? hint : null;
  const look = `.tl-row${tone ? `.${tone}` : ""}${wraps ? ".wraps" : ""}${why ? ".why" : ""}`;
  if (!onToggle) return h(`div${look}`, { "data-tip": tip }, parts);
  return h(`button${look}`, { type: "button", "data-tip": tip, "aria-expanded": leads ? null : String(Boolean(open)), "aria-controls": open || moved ? controls : null, "data-focus": focus, onclick: onToggle }, parts);
}

const saidAs = (said) => (said.why === undefined ? { aside: side(said.text, said.tone) } : { fault: said });

function step(...children) {
  return h("div.tl-step", {}, ...children);
}

function entry(ctx, item, props, body) {
  const open = opened(item, ctx.expanded);
  const moved = moving === flipKey(item);
  const fold = open || moved ? h(`div.fold${moved ? (open ? ".opening" : ".closing") : ""}`, { id: `fold-${item.id}` }, h("div.fold-in", {}, body())) : null;
  return step(headOf(ctx, item, props, { open, moved }), fold);
}

function headOf(ctx, item, props, { open, moved }) {
  const key = flipKey(item);
  const turn = () => {
    toggled = key;
    ctx.toggle(key);
  };
  return row({ ...props, open, moved, controls: `fold-${item.id}`, focus: key, onToggle: turn });
}

function renewed(node, ctx, item, props, body) {
  const open = opened(item, ctx.expanded);
  const [head, fold] = node.children;
  const shown = Boolean(fold) && !fold.classList.contains("closing");
  if (moving === flipKey(item) || open !== shown) return null;
  head.replaceWith(headOf(ctx, item, props, { open, moved: false }));
  return { stale: open ? (ctx.place || place)(fold.firstElementChild, body()) : false };
}

function keep(ctx, key, deps, build, renew) {
  return ctx.kept ? ctx.kept.row(ctx, key, deps, build, renew) : build(ctx);
}

function fileName(path, ctx) {
  const shown = relative(path, ctx.root);
  return h("button.tl-file", { type: "button", "data-tip": shown === split(shown).base ? null : shown, onclick: () => ctx.openFile?.(shown) }, split(shown).base);
}

function outputLines(lines) {
  return lines.map(({ text, wraps }) => h(`div.out-line${wraps ? ".wraps" : ""}${leftOut(text) ? ".left-out" : ""}`, {}, text || " "));
}

function output(item, ctx) {
  const lines = linesOf(item);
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

function slimEdit(item, ctx, told, onOpen = null) {
  const change = changeKept(item);
  const shown = relative(pathOf(item), ctx.root);
  const body = () =>
    codeCard({
      className: "inset",
      label: h("span.code", {}, shown),
      copy: String((item.name === "Edit" ? item.input.new_string : item.input.content) ?? ""),
      body: diffBlock({ rows: change.rows, language: languageOf(shown), open: ctx.expanded.has(item.id), onToggle: () => ctx.toggle(item.id), ...(onOpen ? { onOpen, openLabel: t("Open plan") } : {}) }),
    });
  return entry(ctx, item, { hint: shown, ...told }, body);
}

function edit(item, ctx, verb) {
  if (planFile(item)) return slimEdit(item, ctx, { mark: GLYPHS[item.name], lead: verb, code: split(pathOf(item)).base, aside: delta(changeKept(item).added, changeKept(item).removed) }, () => ctx.openPlan?.());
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
  const change = changeKept(item);
  const told = item.status === "failed" ? { fault: outcome(item) } : { aside: delta(change.added, change.removed) };
  return step(row({ mark: GLYPHS[item.name], tone: toneOf(item), lead: verb, code: split(shown).base, hint: shown, ...told, onToggle: turn, focus: `edit:${item.id}` }));
}

function jobSaid(job, live) {
  const last = lastLine(job.text);
  if (job.polling || (job.state === "running" && live)) return { text: t("Running…"), tone: "" };
  if (job.state === "stopped") return { text: t("Stopped|state"), tone: "" };
  if (job.exit && !(job.tests && broke(job.tests))) return { text: t("Exit {}", job.exit), tone: "bad" };
  if (job.tests && !(printedExit(last) && !broke(job.tests))) return testsSaid(job.tests);
  return { text: job.state ? (printedExit(last) ? last : "") : t("In the background"), tone: "" };
}

function commandOf(job, root) {
  const input = job.start?.input || {};
  if (!job.start) return job.id;
  return String(input.description || (job.start.name === "Bash" ? within(input.command, root) : "") || input.workflow || input.name || input.run || job.id).split("\n")[0];
}

const isRunning = (card) => card.state === "running";

function command(item, ctx, verb, card, job) {
  const input = item.input || {};
  const repl = item.name === "REPL";
  const text = String((repl ? input.code : input.command) ?? "");
  const ask = ctx.asks?.get(item.id);
  const tests = job ? job.tests : item.tests;
  const said = job ? jobSaid(job, isRunning(card)) : tests && item.status !== "running" && (item.status !== "failed" || broke(tests)) ? testsSaid(tests) : outcome(item);
  const printed = job?.text ? { ...item, output: job.text, told: "" } : item;
  const copy = String(printed.output ?? "").trim() || text;
  const body = () => codeCard({ className: "inset", label: labelOf(item), copy, body: h("div.t-run", {}, commandLine(text, repl ? "›" : "$"), ask ? h("p.tl-asked", {}, detailOf(ask)) : null, verdict(printed), output(printed, ctx)) });
  const name = item.name === "Monitor" ? String(input.description || input.command || input.ws?.url || "") : within(text, ctx.root);
  const about = String(input.description || "").trim();
  const told = about ? { name: about, hint: name.split("\n")[0] } : { lead: verb, code: name.split("\n")[0], full: name };
  return entry(ctx, item, { mark: tests ? taskMark("flask") : GLYPHS[item.name], tone: job?.exit || item.missing ? "fail" : toneOf(item), ...told, ...saidAs(said) }, body);
}

function polled(job, ctx, card) {
  const first = job.polls[0];
  const item = { id: `poll-${first.id}`, name: "TaskOutput", status: job.polling ? "running" : "done", output: job.text };
  const said = jobSaid(job, isRunning(card));
  const code = commandOf(job, ctx.root);
  const props = { mark: job.tests ? taskMark("flask") : "terminal", tone: job.exit ? "fail" : "", lead: verbOf(item), code, aside: side(said.text, said.tone) };
  const node = job.text ? entry(ctx, item, props, () => codeCard({ className: "inset", label: labelOf({ name: "Bash" }), copy: job.text, body: [verdict({ ...job.polls.at(-1), name: "TaskOutput" }), output(item, ctx)] })) : step(row(props));
  node.dataset.item = `${first.id}:0`;
  node.dataset.holds = job.polls.map((each) => each.id).join(" ");
  return node;
}

function labelled(item) {
  const list = Array.isArray(item.input?.todos) ? item.input.todos : [];
  const now = list.find((todo) => todo.status === "in_progress");
  return now ? now.content || now.activeForm || "" : "";
}

function label(name) {
  return h("div.tl-step.tl-mark", {}, h("div.tl-label", {}, name));
}

function other(item, ctx, verb, job) {
  const input = item.input || {};
  const where = input.path && input.pattern ? relative(input.path, ctx.root) : "";
  const props = { mark: GLYPHS[item.name] || "tool", tone: toneOf(item), lead: verb, code: job ? commandOf(job, ctx.root) : targetOf(item, ctx.root), dim: where, hint: pathOf(item), fault: item.status === "failed" ? outcome(item) : null };
  if (!String(item.output ?? "").trim()) return step(row(props));
  return entry(ctx, item, props, () => codeCard({ className: "inset", label: labelOf(item), copy: String(item.output), body: output(item, ctx) }));
}

function tool(item, ctx, card, job) {
  const input = item.input || {};
  const verb = verbOf(item);
  if (item.status === "running" && ctx.asking === item.name) {
    if (ctx.held) return null;
    const target = pathOf(item) ? split(relative(pathOf(item), ctx.root)).base : input.description || within(input.command, ctx.root).split("\n")[0];
    return step(row({ mark: "wait", tone: "wait", lead: verb, code: target }));
  }
  if (item.name === "Read" && item.status !== "failed") return step(row({ mark: "doc", tone: "quiet", lead: verb, code: fileName(String(input.file_path ?? ""), ctx) }));
  if (isEdit(item)) return edit(item, ctx, verb);
  if (COMMANDS.has(item.name)) return command(item, ctx, verb, card, job);
  return other(item, ctx, verb, job);
}

function agent(item, ctx) {
  const told = item.status === "failed" ? { fault: outcome(item) } : { aside: side(item.status === "running" ? t("Working…") : t("Finished")) };
  const stopped = item.stopped && item.status !== "running";
  const props = { mark: item.status === "running" ? working() : "spark", tone: stopped ? "" : toneOf(item), lead: t("Agent"), name: item.label, ...(stopped ? { aside: side(t("Stopped|state")) } : told) };
  if (item.own && ctx.openAgent) return step(row({ ...props, leads: true, focus: `agent:${item.id}`, onToggle: () => ctx.openAgent(item.call) }));
  if (!item.output) return step(row(props));
  return entry(ctx, item, props, () => h("div.tl-doc.inset.prose", { html: markdown(toldOf(item)) }));
}

function planText(item, card, pending) {
  return slot("plan", { card, item, pending }) || h("div.prose", { html: markdown(item.plan) });
}

function plan(item, items, index, card, ctx, before) {
  const after = items.slice(index + 1);
  const nextPlan = after.findIndex((each) => each.kind === "plan");
  const verdict = (nextPlan < 0 ? after : after.slice(0, nextPlan)).find((each) => each.kind === "verdict");
  if (!verdict && nextPlan < 0 && card.planState === "pending") return planDoc(item, planText(item, card, true));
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
  const steps = before.filter((node) => node.classList.contains("tl-step")).reduce((sum, node) => sum + stepsIn(node), 0);
  return h("button.link", { type: "button", "aria-expanded": String(open), onclick: () => ctx.toggle(key) }, open ? t("Hide how it was planned") : many("How it was planned · {} step", "How it was planned · {} steps", steps));
}

function judgedBy(item, ctx) {
  const by = item.by?.name ? avatar(item.by, { tag: "span.avatar.tl-who", people: ctx.people?.() || [], label: true }) : null;
  if (!item.approved) return step(row({ mark: "list", tone: "quiet", lead: item.edited ? t("Kept planning with changes") : t("Kept planning"), dim: item.said || "", aside: by }));
  return step(row({ mark: "check", lead: item.edited ? t("Approved with changes") : t("Approved"), aside: by }));
}

function brief(card, ctx) {
  const by = card.owner?.name ? avatar(card.owner, { tag: "span.avatar.tl-who", people: ctx.people?.() || [], label: true }) : null;
  const body = () => slot("brief", { card, draft: false }) || h("div.tl-doc.inset.prose", { html: markdown(card.description || card.title || "") });
  const node = entry(ctx, { id: BRIEF, status: "done" }, { mark: "doc", lead: t("Brief"), dim: by ? personOf(card.owner, ctx.people?.()).name : "", aside: by }, body);
  node.dataset.item = BRIEF;
  return node;
}

function draft(card, ctx) {
  const start = ctx.start?.(card);
  const node = step(
    row({ mark: "wait", tone: "wait", lead: t("Draft") }),
    h(
      "section.tl-ask.tl-draft.inset",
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
  if (handStopped(card)) return h("div.actions.tl-line-acts", {}, h("button.btn", { type: "button", onclick: ctx.retry }, icon("play"), t("Resume")));
  if (ctx.halted) return h("div.tl-halt", {}, row({ mark: "cross", tone: "quiet", lead: t("Stopped|state") }));
  const lack = ctx.lack?.(card);
  if (lack) {
    const other = lack.kind === "model" ? t("Choose a model") : t("Choose another model");
    return h(
      "div.actions.tl-fail-acts",
      {},
      lack.connect ? h("button.btn.primary", { type: "button", onclick: lack.connect }, t("Connect again"), h("kbd", {}, "↵")) : null,
      h(`button.btn${lack.connect ? "" : ".primary"}`, { type: "button", onclick: lack.choose }, other, lack.connect ? null : h("kbd", {}, "↵")),
      h("button.say.no", { type: "button", onclick: ctx.halt }, glyph("cross"), t("Leave as is")),
    );
  }
  return h(
    "div.actions.tl-fail-acts",
    {},
    failActs(card, { retry: ctx.retry, choose: ctx.choose, investigate: ctx.investigate, stop: h("button.say.no", { type: "button", onclick: ctx.halt }, glyph("cross"), t("Leave as is")), quiet: Boolean(fixNow(card)) }),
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
  const selection = globalThis.getSelection?.();
  const chosen = (node) => selection && !selection.isCollapsed && node.contains(selection.anchorNode);
  for (const node of nodes) if (!chosen(node)) node.textContent = upto(kept.pieces, kept.shown);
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

function answerOn(node, item, ask) {
  const head = node.querySelector(".tl-row") || node.querySelector(".ed-fold");
  if (!head || (isEdit(item) && !ask.choice && !refused(ask))) return;
  const detail = detailOf(ask);
  const no = refused(ask);
  const words = spoken(ask) && !no ? h("span.tl-answer-said", {}, wordsOf(ask)) : null;
  const mark = h(`span.tl-answer${no ? ".bad" : ""}`, { role: "img", "aria-label": detail, "data-tip": detail, "data-side": "top" }, glyph("shield", 14), words);
  const last = head.querySelector(".tl-caret");
  const why = head.querySelector(".tl-why");
  (last || why) ? (last || why).before(mark) : head.append(mark);
  if (no && ask.choice !== "no" && why) why.replaceWith(h("span.tl-why", {}, wordsOf(ask)));
}

function noted(item, ctx, card) {
  if (item.about === "issue") return step(row({ mark: markOf(item.tracker), tone: "fail", lead: item.tracker.name, code: card.key, fault: { text: "", why: item.text, tone: "bad" } }));
  if (item.about === "account") return step(row({ mark: "info", tone: "quiet", lead: t("Now on the server's {} account", brandName(item.provider)), wraps: true }));
  const mark = item.about === "pull" ? taskMark("pull") : NOTES[item.about] || "info";
  return step(row({ mark, tone: item.about === "fail" ? "fail" : "quiet", lead: coded(item.text), wraps: true }));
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

const briefKey = (card) => JSON.stringify([card.title, card.description, card.source, card.brief, card.owner]);

function workingNow(card, ctx) {
  const kind = ctx.items.at(-1)?.kind;
  return keep(ctx, "working", [retrying(ctx.items), kind === "tool" || kind === "agent", card.startedAt], () => workingRow(card));
}

function workingRow(card) {
  const trying = retrying(card.items);
  if (trying) return h("div.tl-step.working", {}, row({ mark: working(), tone: "thinking", lead: trying.text, wraps: true }));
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

function repeatedNow(item, index, items) {
  return item.kind === "text" && repeated(items, index);
}

function planDeps(items, index, card) {
  let verdict = null;
  for (let at = index + 1; at < items.length; at += 1) {
    if (items[at].kind === "plan") return [verdict, true];
    if (items[at].kind === "verdict") verdict ||= items[at];
  }
  return [verdict, false, card.planState, pendingPlan(verdict, false, card) ? {} : null];
}

const pendingPlan = (verdict, revised, card) => !verdict && !revised && card.planState === "pending";

function lay(card, ctx, to, planned, live = false) {
  const items = ctx.items;
  const people = ctx.people?.() || [];
  const jobs = jobsOf(items);
  const hasAgents = items.some((item) => item.kind === "agent");
  const lastError = items.findLastIndex((item) => item.kind === "error");
  const planAt = items.findIndex((item) => item.kind === "plan");
  const running = isRunning(card);
  let labelNow = "";

  function made(item, index) {
    const ask = ctx.asks.get(item.id);
    const kept = (deps, build, key = item.id) =>
      keep(ctx, key, [item, ctx.root, ask, ...deps], (view) => {
        const node = build(view);
        if (!node) return null;
        node.dataset.item ||= `${item.id}:0`;
        if (ask) answerOn(node, item, ask);
        return node;
      });
    switch (item.kind) {
      case "user":
        return kept([people, Boolean(ctx.rewindTo)], (view) => {
          const bubble = h("div.bubble", {}, item.text, shownImages(card, item.images, !item.text), item.checkpoint && view.rewindTo ? rewinder(item, ctx) : null);
          return item.by?.name ? h("div.bubble-row", {}, avatar(item.by, { tag: "span.avatar", people, label: true }), bubble) : bubble;
        });
      case "thought":
        return kept([item.status === "running" && running], (view) => thought(item, card, view));
      case "text": {
        if (repeatedNow(item, index, items)) return null;
        const last = running && index === items.length - 1;
        return kept([last], () => h(`div.tl-step.tl-say${last ? ".live" : ""}`, {}, h("div.prose.tl-prose", { html: markdown(item.text) })));
      }
      case "tool": {
        if (item.name === "TodoWrite") {
          const name = labelled(item);
          if (!name || name === labelNow) return null;
          labelNow = name;
          return kept([name], () => label(name));
        }
        if (remembers(item)) return null;
        if (HIDDEN.has(item.name) && !(item.name === "Agent" && !hasAgents)) return null;
        if (item.name === "AskUserQuestion" && item.status !== "failed") return null;
        if (item.name === "Prototype" && !item.input?.drawing) return null;
        if ((item.name === "DrawScreen" || item.name === "Prototype") && (item.status !== "failed" || item.ok !== false)) return kept([slot("drawing-key", { card, item })], (view) => slot("drawing", { card, item, again: view.expanded }));
        const tied = jobs.get(item.id);
        const job = knownBy(tied, tied && jobOf(card, tied.id));
        if (job?.polls.includes(item)) return job.polls.at(-1) === item ? kept([jobKey(job), running && job.state, commandOf(job, ctx.root)], (view) => polled(job, view, card), `poll-${job.polls[0].id}`) : null;
        const held = item.status === "running" ? [ctx.asking, ctx.held] : [];
        return kept([...held, ctx.own.has(item.id), jobKey(job), Boolean(job) && running], (view) => tool(item, view, card, job));
      }
      case "agent":
        return kept([], (view) => agent(item, view));
      case "plan": {
        const before = index === planned ? joined(lay(card, ctx, planned, -1)) : [];
        return kept([...planDeps(items, index, card), ...before], (view) => plan(item, items, index, card, view, before));
      }
      case "verdict":
        return kept([people, planAt >= 0 && planAt < index], (view) => (planAt >= 0 && planAt < index ? judgedBy(item, view) : h("div.bubble", {}, item.said)));
      case "result": {
        const stopped = cutShort(items, index);
        if (stopped && saidBefore(items, index)) return null;
        const tally = stopped ? "" : tallyOf(items, index);
        return kept([tally], () => answer(item, tally));
      }
      case "ask":
        return item.status === "pending" || item.drawing || item.from || item.ask === "review" || ctx.answered.has(item.id) ? null : kept([], (view) => asked(item, view));
      case "review":
        return kept(ctx.finding?.deps(item) || [], (view) => slot("review", { item, card, ctx: view }));
      case "pull":
        return kept([people, item.at ? ago(item.at) : ""], (view) => slot("pull", { item, ctx: view }));
      case "note":
        return UNDRAWN.has(item.about) || (makes(card) && item.about === "branch") ? null : kept([card.key], (view) => noted(item, view, card));
      case "console": {
        if (!interrupted(item)) return tallyOf(items, index + 1) ? null : kept([], () => consoleOutput(item));
        const spent = items[endOf(items, index)]?.duration || 0;
        return kept([spent], () => h("p.tl-cut", {}, spent ? `${t("Interrupted")} · ${took(spent)}` : t("Interrupted")));
      }
      case "error": {
        const last = index === lastError;
        const lack = last ? ctx.lack?.(card) : null;
        const acts = last && card.state === "failed" ? [Boolean(ctx.retry), Boolean(ctx.halted), Boolean(fixNow(card)), lack?.provider ?? null, Boolean(lack?.connect), failingOf(card).times] : [last];
        const lead = (lack && needed(card)) || (last && card.state === "failed" ? failedLead(card) : t("Failed|state"));
        return kept(acts, (view) => step(row({ mark: "fail", tone: "fail", lead }), lack ? null : h("pre.tl-error.inset", {}, item.text), last ? failed(card, view) : null));
      }
      default:
        return null;
    }
  }
  const drawn = [];
  items.slice(0, to).forEach((item, index) => {
    if (planned > 0 && index < planned) return;
    const given = ctx.asks.get(item.id);
    if (files(item, ctx.asking) && !(given && (spoken(given) || refused(given)))) return void drawn.push({ item, path: relative(pathOf(item), ctx.root) });
    const node = made(item, index);
    if (!node) return;
    const ask = ctx.asks.get(item.id);
    drawn.push({ item, node, stands: node.classList.contains("drawing") || Boolean(ask && spoken(ask)) });
  });
  const tools = { entry, renewed, joined, keep, took, row, step, moves: (id) => moving === id, turned: (id) => (toggled = id) };
  return stretchesOf(drawn, { live, asking: ctx.asking }).flatMap((run) => (run.items ? fileLine(run, ctx, tools) : run.grouped ? explored(run, ctx, tools) : run.list.map((each) => each.node)));
}

export function timeline(card, ctx) {
  moving = toggled;
  toggled = null;
  const items = ctx.kept ? ctx.kept.shared(card.items) : card.items;
  ctx.items = items;
  const waiting = items.find((item) => item.kind === "ask" && item.status === "pending" && item.ask === "permission");
  ctx.asks = permitted(items);
  ctx.answered = new Set([...ctx.asks.values()].map((ask) => ask.id));
  ctx.asking = waiting?.tool || "";
  const near = ctx.near?.();
  ctx.own = openByItself(items.filter((item) => !files(item)), near);
  ctx.beheld = ctx.reads?.() ? near : null;
  ctx.names = namesOf(items, ctx.root);
  const held = ctx.plain ? null : ctx.waiting?.(card) || null;
  ctx.held = Boolean(held);
  const main = !ctx.plain && !ctx.apart;
  if (main && card.column === "backlog" && !items.length && card.state !== "running") {
    ctx.kept?.finish();
    return entering(card, [draft(card, ctx), ...unsentRows(card, ctx)]);
  }
  const live = card.state === "running" && !held;
  const nodes = lay(card, ctx, items.length, main ? decided(items) : -1, live && !retrying(items));
  if (main) nodes.unshift(keep(ctx, BRIEF, [briefKey(card), ctx.people?.()], (view) => brief(card, view)));
  if (main) nodes.push(...[slot("reviewed", { card, ctx })].filter(Boolean));
  if (main) nodes.push(...[slot("ready", { card, ctx })].filter(Boolean));
  if (card.state === "failed" && ctx.retry && !items.some((item) => item.kind === "error")) nodes.push(step(handStopped(card) ? row({ mark: "wait", lead: t("Paused") }) : row({ mark: "fail", tone: "fail", lead: t("Failed|state") }), failed(card, ctx)));
  if (main) nodes.push(...unsentRows(card, ctx));
  if (held) nodes.push(waitingRow(held));
  if (main && queued(card)) nodes.push(step(row({ mark: "wait", lead: placeSaid(card) }), inLine(card, ctx.line)));
  const pondering = items[items.length - 1]?.kind === "thought" && items[items.length - 1].status === "running";
  if (live && !pondering && !isLive(nodes.at(-1))) nodes.push(workingNow(card, ctx));
  ctx.kept?.finish();
  return entering(card, joined(nodes));
}

function unsentRows(card, ctx) {
  return (ctx.unsent?.(card) || []).map((entry) => unsentRow(entry, { me: ctx.me?.(), people: ctx.people?.() }));
}

function inLine(card, line) {
  if (!line) return null;
  return h(
    "div.actions.tl-line-acts",
    {},
    frontable(card) ? h("button.btn", { type: "button", onclick: line.front }, icon("arrowUp"), t("Move to front")) : null,
    h("button.btn.ghost", { type: "button", onclick: line.out }, t("Take out of the queue")),
  );
}

function waitingRow(held) {
  const node = held.body ? step(row({ mark: "wait", tone: "wait", lead: t("Waiting on you") }), h("div.tl-ask.inset", {}, held.body)) : step(row({ mark: "wait", lead: held.lead, wraps: true }));
  node.dataset.item = held.key || "waiting";
  return node;
}

function flag(node, name, on) {
  if (node.classList.contains(name) !== on) node.classList.toggle(name, on);
}

function joined(nodes) {
  let previous = null;
  for (const node of nodes) {
    const steps = node.classList.contains("tl-step");
    if (previous) flag(previous, "links", steps);
    flag(node, "joined", Boolean(steps && previous));
    previous = steps ? node : null;
  }
  if (previous) flag(previous, "links", false);
  return [...nodes];
}
