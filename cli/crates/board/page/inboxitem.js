import { h, icon, ago, replace } from "./dom.js";
import { api, attempt, open, state } from "./app.js";
import { alwaysOf, answersOf, permissionShown, questionCard, questionOf, whyAsked } from "./asking.js";
import { docOf, loadDiff } from "./diffs.js";
import { drawingOf, drawingView } from "./drawing.js";
import { glyph } from "./glyphs.js";
import { progressOf, viewedOf } from "./inboxreview.js";
import { markdown } from "./md.js";
import { planDoc } from "./plandoc.js";
import { awaited } from "./made.js";
import { askFix, openPull } from "./mergeway.js";
import { FIXES, readingNow, readingSaid } from "./pulls.js";
import { lacking } from "./lastmodels.js";
import { askModel } from "./askmodel.js";
import { investigate } from "./investigating.js";
import { failActs, failedLead, repeats } from "./failacts.js";
import { found, needed, troubles, unsettled } from "./reason.js";
import { offerFor } from "./rules.js";
import { slot } from "./slots.js";
import { t } from "./words.js";

function clock() {
  const holder = document.createElement("span");
  holder.innerHTML = '<svg class="glyph" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="6.3"/><path d="M8 4.6V8l2.3 1.4"/></svg>';
  return holder.firstElementChild;
}

export function kindGlyph(item) {
  if (item.done === "snoozed") return h("span.in-glyph", {}, clock());
  if (item.done === "merged") return h("span.in-glyph.merged", {}, icon("merged"));
  if (item.done) return h("span.in-glyph", {}, glyph(item.done === "unanswered" || item.done === "closed" ? "cross" : "done"));
  if (item.kind === "failed" || FIXES[item.kind]) return h("span.in-glyph.stop", {}, glyph("fail"));
  return h("span.in-glyph.wait", {}, glyph("wait"));
}

export const reviewOf = (item) => ({ name: "card", look: "review", id: item.card.id });

const firstLine = (text) => String(text || "").split("\n")[0];

const DONE = {
  answered: () => t("Answered"),
  unanswered: () => t("Not answered"),
  accepted: () => t("Plan approved"),
  settled: () => t("Plan settled"),
  approved: () => t("Approved"),
  merged: () => t("Merged"),
  closed: () => t("Closed"),
  moved: () => t("Reviewed"),
  fixed: () => t("Resolved"),
  recovered: () => t("Running again"),
};

export function metaOf(item) {
  if (item.done === "snoozed") return t("Snoozed until {}", new Date(item.until).toLocaleString([], { weekday: "short", hour: "numeric", minute: "2-digit" }));
  if (item.done) return DONE[item.done]();
  if (item.kind === "question") return questionOf(item.card, item.ask);
  if (item.kind === "permission") return item.ask.tool === "Bash" ? t("Wants to run a command") : t("Asks to use {}", item.ask.tool);
  if (item.kind === "plan") return t("Plan ready");
  if (item.kind === "result") return awaited(item.card) === "approve" ? t("Ready to approve") : t("Needs your answer");
  if (item.kind === "review" && unsettled(item.card)) return found(item.card).lead;
  if (item.kind === "pull") return t("Pull request not opened");
  if (item.kind === "review") return t("Changes ready");
  if (item.kind === "merge") return t("Ready to merge");
  if (FIXES[item.kind]) return troubles(item.kind, item.event).lead;
  return item.error ? firstLine(item.error.text) : t("Stopped|state");
}

function head(item) {
  const card = item.card;
  return [
    card.key ? h("p.in-key", {}, card.key) : null,
    h("h2.in-head", {}, h("button.in-link", { type: "button", "data-id": card.id, "data-tip": t("Open task"), "data-side": "top", onclick: () => open({ name: "card", id: card.id }) }, card.title)),
  ];
}

async function answer(item, body) {
  return attempt(() => api("POST", `/api/cards/${item.card.id}/answer`, { asked: item.ask.asked, ...body }));
}

function permission(item, held) {
  const choose = (id) => held.settle(() => answer(item, { choice: id }));
  const button = (id, look, label, letter, mark, tip = null) =>
    h(`button.say.${look}`, { type: "button", "data-letter": letter.toLowerCase(), "data-tip": tip, "data-side": "top", disabled: held.sending, onclick: () => choose(id) }, mark ? glyph(mark) : null, label, mark ? key(letter) : null);
  const always = alwaysOf(item.ask);
  const openTask = h("button.say.quiet.in-open", { type: "button", onclick: () => open({ name: "card", id: item.card.id }) }, t("Open task"), key("↵"));
  const why = whyAsked(item.ask);
  return [
    why.about,
    permissionShown(item.ask, item.card.worktree || item.card.repo || ""),
    why.reason,
    h("div.actions.in-actions", {}, button("yes", "yes", t("Accept"), "Y", "check"), button("no", "no", t("Dismiss"), "N", "cross"), always ? button("always", "quiet.scoped", always.label, "A", "", always.text) : null, openTask),
    offerFor(item.ask, item.card, { busy: held.sending ? "sent" : "", choose }),
  ];
}

function question(item, held) {
  const drawn = item.ask.drawing && drawingOf(item.card);
  if (drawn) return drawingView(item.card, drawn, { again: (held.again ||= new Set()), settle: held.settle });
  const kept = (held.question ||= { picked: [], others: [] });
  const submit = () => held.settle(() => answer(item, { answers: answersOf(item.ask, kept.picked, kept.others) }));
  return questionCard(
    item.ask,
    kept.picked,
    kept.others,
    (index, label, single) => {
      if (single) return held.settle(() => answer(item, { answers: [[label]] }));
      const chosen = (kept.picked[index] ||= new Set());
      if (!item.ask.questions[index].multi) chosen.clear();
      chosen.has(label) ? chosen.delete(label) : chosen.add(label);
      held.repaint();
    },
    state.may.drive ? (index, text) => (kept.others[index] = text) : null,
    submit,
  );
}

function plan(item, held) {
  const doc = docOf(item.card.id);
  doc.settle = held.settle;
  const shown = item.plan || { plan: item.card.plan || "" };
  return [planDoc(shown, slot("plan", { card: item.card, item: item.plan, pending: true }) || h("div.prose", { html: markdown(shown.plan || "") }))];
}

export function retry(item) {
  const card = item.card;
  if (lacking(card, state)) return open({ name: "card", id: card.id });
  if (card.unheard) return attempt(() => api("POST", `/api/cards/${card.id}/start`));
  if (card.session || !["backlog", "planning"].includes(card.column)) return attempt(() => api("POST", `/api/cards/${card.id}/message`, { text: t("Carry on from where you stopped") }));
  return attempt(() => api("POST", `/api/cards/${card.id}/start`));
}

const CHECKS = {
  passing: ["check", () => t("Checks passing")],
  failing: ["cross", () => t("Checks failing")],
  pending: ["wait", () => t("Checks running")],
};

function checks(pull) {
  const known = CHECKS[pull.checks];
  if (!known) return null;
  const total = Number(pull.checksTotal) || 0;
  const said = known[1]();
  return h(`span.in-checks.${pull.checks}`, { "data-tip": said, "aria-label": total ? `${said}: ${pull.checksPassed || 0}/${total}` : said }, glyph(known[0], 14), total ? `${Number(pull.checksPassed) || 0}/${total}` : null);
}

function factsOf(card) {
  const pull = card.pull || {};
  const added = Number(pull.additions ?? card.added) || 0;
  const removed = Number(pull.deletions ?? card.removed) || 0;
  return h(
    "p.in-facts",
    {},
    pull.number ? h("span.in-pull", {}, icon("pull"), `#${pull.number}`) : null,
    added || removed ? h("span.in-delta", {}, h("span.add", {}, `+${added}`), h("span.del", {}, `−${removed}`)) : null,
    checks(pull),
    readingNow(card) ? h("span", {}, readingSaid(card.opinion)) : null,
  );
}

function filled(element, found) {
  if (!found) return element.remove();
  const tip = found.clusters ? t("{} of {} clusters reviewed", found.done, found.all) : t("{} of {} viewed", found.done, found.all);
  element.classList.remove("waiting");
  element.setAttribute("data-tip", tip);
  element.setAttribute("aria-label", tip);
  replace(element, h("span.in-bar", { "aria-hidden": "true" }, h("i", { style: { width: `${(found.done / found.all) * 100}%` } })), h("span", { "aria-hidden": "true" }, `${found.done}/${found.all}`));
}

function progressView(card) {
  if (!card.worktree) return null;
  const element = h("div.in-progress.waiting", { role: "img" }, h("span.in-bar", { "aria-hidden": "true" }));
  const doc = docOf(card.id);
  const fill = () => doc.diff !== null && filled(element, progressOf(doc.diff, doc.map, viewedOf(card.id)));
  fill();
  loadDiff(card.id).then(() => element.isConnected && fill());
  return element;
}

const key = (letter) => h("kbd", {}, letter);

function actions(item, held, more) {
  const openTask = item.kind === "review" && !item.done ? null : h("button.btn", { type: "button", onclick: () => open({ name: "card", id: item.card.id }) }, t("Open task"), more.primary ? null : key("↵"));
  const later = item.done ? null : h("button.btn.ghost.in-snooze", { type: "button", onclick: () => held.snooze() }, clock(), t("Snooze"));
  return h("div.actions.in-actions", {}, more.primary || null, openTask, later);
}

function body(item, held) {
  if (item.done) return [h("p.in-facts", {}, kindGlyph(item), metaOf(item), h("i.sep"), ago(item.at))];

  if (item.kind === "question") return [question(item, held)];
  if (item.kind === "plan") return plan(item, held);
  if (item.kind === "review" || item.kind === "pull") return [factsOf(item.card), progressView(item.card)];
  if (item.kind === "merge" || FIXES[item.kind]) return [factsOf(item.card), item.kind === "merge" ? null : h("p.in-line", {}, metaOf(item))];
  if (item.kind === "failed" && item.error && !needed(item.card)) return [repeats(item.card) ? h("p.in-line", {}, failedLead(item.card)) : null, h("pre.tl-error", {}, item.error.text.trim())];
  return [h("p.in-line", {}, (item.kind === "failed" && needed(item.card)) || item.error?.text.trim() || metaOf(item))];
}

function primary(item, held) {
  if (item.done) return null;
  if (item.kind === "review") return h("button.btn.primary", { type: "button", onclick: () => open(reviewOf(item)) }, t("Review|verb"), key("↵"));
  if (item.kind === "pull") return h("button.btn.primary", { type: "button", onclick: () => held.settle(() => openPull(item.card.id)) }, t("Try again"));
  if (FIXES[item.kind]) return h("button.btn.primary", { type: "button", onclick: () => held.settle(() => askFix(item.card.id, item.kind)) }, FIXES[item.kind]());
  if (item.kind === "failed" && lacking(item.card, state)) return h("button.btn.primary", { type: "button", onclick: () => held.settle(() => retry(item)) }, icon("refresh"), t("Retry"), key("R"));
  if (item.kind === "failed") return failActs(item.card, { retry: () => held.settle(() => retry(item)), choose: () => askModel(item.card.id, () => held.settle(() => retry(item))), investigate: () => investigate(item.card), key: "R" });
  return null;
}

export function detailOf(item, held) {
  if (item.kind === "permission" && !item.done) return [...head(item), ...permission(item, held)];
  return [...head(item), ...body(item, held), actions(item, held, { primary: primary(item, held) })];
}
