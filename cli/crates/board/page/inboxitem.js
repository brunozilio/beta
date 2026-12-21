import { h, icon, ago } from "./dom.js";
import { api, attempt, open, projectName, state } from "./app.js";
import { answersOf, permissionCard, permissionMenu, questionCard } from "./asking.js";
import { face } from "./cardprops.js";
import { pullTitle, shownPerson } from "./cardview.js";
import { glyph } from "./glyphs.js";
import { markdown } from "./md.js";
import { verdictOf } from "./verdict.js";
import { t } from "./words.js";

const GLYPHS = { question: "help", permission: "shield", plan: "doc", failed: "fail" };

export function kindGlyph(item) {
  if (item.done === "snoozed") return h("span.in-glyph", {}, icon("history"));
  if (item.done === "merged") return h("span.in-glyph", {}, icon("merged"));
  if (item.done) return h("span.in-glyph", {}, glyph(item.done === "unanswered" || item.done === "closed" ? "cross" : "done"));
  if (item.kind === "review") return h("span.in-glyph.pass", {}, icon("pull"));
  return h(`span.in-glyph.${item.kind === "failed" ? "stop" : "wait"}`, {}, glyph(GLYPHS[item.kind]));
}

export const reviewOf = (item) => ({ name: "card", panes: [{ look: "review", id: item.card.id }] });

const firstLine = (text) => String(text || "").split("\n")[0];

const DONE = {
  answered: () => t("Answered"),
  unanswered: () => t("Not answered"),
  accepted: () => t("Plan approved"),
  settled: () => t("Plan settled"),
  merged: () => t("Merged"),
  closed: () => t("Closed"),
  moved: () => t("Reviewed"),
  recovered: () => t("Running again"),
};

export function metaOf(item) {
  if (item.done === "snoozed") return t("Snoozed until {}", new Date(item.until).toLocaleString([], { weekday: "short", hour: "numeric", minute: "2-digit" }));
  if (item.done) return DONE[item.done]();
  if (item.kind === "question") return item.ask.questions?.[0]?.text || t("Has a question");
  if (item.kind === "permission") return t("Asks to use {}", item.ask.tool);
  if (item.kind === "plan") return t("Plan ready");
  if (item.kind === "review") return t("Changes ready");
  return item.error ? firstLine(item.error.text) : t("Stopped|state");
}

function head(item) {
  const card = item.card;
  const tag = [card.key, projectName(card)].filter(Boolean).join(" · ");
  const { person } = shownPerson(card);
  return [
    tag || person ? h("p.in-key", {}, person ? face(person, ".small") : null, tag) : null,
    h("h2.in-head", {}, h("button.in-link", { type: "button", "data-tip": t("Open task"), "data-side": "top", onclick: () => open({ name: "card", id: card.id }) }, card.title)),
  ];
}

async function answer(item, body) {
  return attempt(() => api("POST", `/api/cards/${item.card.id}/answer`, { asked: item.ask.asked, ...body }));
}

function permission(item, held) {
  const choices = permissionMenu(item.ask).map((choice) =>
    h("button.choice", { type: "button", "data-letter": choice.key.toLowerCase(), disabled: held.sending, onclick: () => held.settle(() => answer(item, { choice: choice.id })) }, h("span.num", {}, choice.key), choice.label),
  );
  return permissionCard(item.ask, item.card.worktree || item.card.repo || "", h("div.choices", {}, choices));
}

function question(item, held) {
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
  const view = (held.verdict ||= { comments: [] });
  const choose = (body) => held.settle(() => attempt(() => api("POST", `/api/cards/${item.card.id}/plan`, body)));
  return [
    h("div.prop-card.in-plan", {}, h("header", {}, h("span.codecard-label", {}, t("Plan"))), h("div.prose.prop-body", { html: markdown(item.plan?.plan || item.card.plan || "") })),
    verdictOf(view, state.may, {
      onAccept: () => choose({ choice: "accept" }),
      onKeep: (text) => choose({ choice: "keep", feedback: text, comments: [] }),
      onOpen: () => ((view.keeping = true), held.repaint(), document.querySelector(".in-detail .verdict-input")?.focus()),
      onClose: () => ((view.keeping = false), held.repaint()),
      repaint: held.repaint,
    }),
  ];
}

export function retry(item) {
  const card = item.card;
  if (card.session) return attempt(() => api("POST", `/api/cards/${card.id}/message`, { text: t("Carry on from where you stopped") }));
  return attempt(() => api("POST", `/api/cards/${card.id}/start`));
}

function facts(item) {
  const card = item.card;
  const added = Number(card.added) || 0;
  const removed = Number(card.removed) || 0;
  return h("p.in-facts", {}, h("span.in-pull", {}, icon("pull"), pullTitle(card.pull)), added || removed ? h("span.in-delta", {}, h("span.add", {}, `+${added}`), h("span.del", {}, `−${removed}`)) : null);
}

const key = (letter) => h("kbd", {}, letter);

function actions(item, held, more) {
  const openTask = h("button.btn", { type: "button", onclick: () => open({ name: "card", id: item.card.id }) }, t("Open task"), more.primary ? null : key("↵"));
  const later = item.done ? null : h("button.btn.ghost.in-snooze", { type: "button", onclick: (event) => held.snooze(event.currentTarget) }, icon("history"), t("Snooze"));
  const wake = item.done === "snoozed" ? h("button.btn.ghost", { type: "button", onclick: () => held.wake() }, t("Wake now")) : null;
  return h("div.actions.in-actions", {}, more.primary || null, openTask, later, wake);
}

function body(item, held) {
  if (item.done) return [h("p.in-facts", {}, kindGlyph(item), metaOf(item), h("i.sep"), ago(item.at))];
  if (item.kind === "permission") return [permission(item, held)];
  if (item.kind === "question") return [question(item, held)];
  if (item.kind === "plan") return plan(item, held);
  if (item.kind === "review") return [facts(item)];
  return [h("p.in-line", {}, metaOf(item))];
}

function primary(item, held) {
  if (item.done) return null;
  if (item.kind === "review") return h("button.btn.primary", { type: "button", onclick: () => open(reviewOf(item)) }, t("Open review"), key("↵"));
  if (item.kind === "failed") return h("button.btn.primary", { type: "button", onclick: () => held.settle(() => retry(item)) }, icon("refresh"), t("Retry"), key("R"));
  return null;
}

export function detailOf(item, held) {
  return [...head(item), ...body(item, held), actions(item, held, { primary: primary(item, held) })];
}
