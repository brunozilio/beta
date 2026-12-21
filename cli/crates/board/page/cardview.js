import { t } from "./words.js";

export const STAGES = [
  { id: "backlog", stage: "brief", name: () => t("Brief"), empty: () => t("Describe a task below") },
  { id: "planning", stage: "plan", name: () => t("Plan|stage"), empty: () => t("Drag a task here") },
  { id: "working", stage: "build", name: () => t("Build") },
  { id: "review", stage: "review", name: () => t("Review|column") },
  { id: "done", stage: "shipped", name: () => t("Shipped") },
];

export const FILLED = { brief: 0, plan: 0, build: 0.5, review: 0.75, shipped: 1 };

const SHOWN_DONE = 20;
const ORDER = ["need", "work", "idle", "fail"];
const HUES = [330, 210, 265, 150, 25, 185];

export function said(card) {
  if (card.state === "failed") {
    const error = [...card.items].reverse().find((item) => item.kind === "error");
    return error ? error.text.split("\n")[0] : t("Stopped|state");
  }
  if (card.state === "waiting") {
    const dialog = card.items.find((item) => item.kind === "dialog" && item.status === "pending");
    if (dialog) return dialog.dialog?.title || t("Needs your answer");
    const asked = [...card.items].reverse().find((item) => item.kind === "ask" && item.status === "pending");
    if (asked?.ask === "permission") return t("Asks to use {}", asked.tool);
    if (asked?.ask === "question") return asked.questions?.[0]?.text || t("Has a question");
    return t("Plan ready");
  }
  if (card.state === "running") {
    const last = [...card.items].reverse().find((item) => item.kind === "tool" || item.kind === "text" || item.kind === "agent");
    if (!last) return t("Starting…");
    if (last.kind === "text") return last.text.split("\n")[0];
    if (last.kind === "agent") return t("Agent {}", last.label);
    const input = last.input || {};
    const target = input.description || input.file_path?.split("/").pop() || input.pattern || input.command || "";
    return `${last.name} ${String(target).slice(0, 60)}`;
  }
  const result = [...card.items].reverse().find((item) => item.kind === "result");
  return result ? result.text.split("\n")[0] : "";
}

function waiting(card) {
  const pending = card.items.some((item) => item.status === "pending" && (item.kind === "dialog" || item.kind === "ask"));
  return { kind: "need", lead: pending ? t("Needs you") : t("Plan ready"), glyph: "wait", unread: true };
}

function failed(card) {
  const error = card.items.some((item) => item.kind === "error");
  return error ? { kind: "fail", lead: t("Failed|state"), glyph: "fail" } : { kind: "fail", lead: t("Stopped|state"), glyph: "stop" };
}

function pulled(pull) {
  if (pull.state === "MERGED") return { kind: "idle", lead: t("Merged"), glyph: "merged", tone: "merged" };
  if (pull.state === "CLOSED") return { kind: "idle", lead: t("Closed"), glyph: "closed", tone: "closed" };
  if (pull.checks === "failing") return { kind: "idle", lead: t("Checks failing"), glyph: "pull", tone: "failing" };
  if (pull.checks === "pending") return { kind: "idle", lead: t("Checks running"), glyph: "pull", tone: "pending" };
  return { kind: "idle", lead: t("In review"), glyph: "pull", tone: "passing" };
}

function resting(card) {
  if (card.column === "backlog") return { kind: "idle", lead: t("Draft"), glyph: "draft" };
  if (card.column === "review") return { kind: "idle", lead: t("In review"), glyph: "" };
  if (card.column === "done") return { kind: "idle", lead: t("Done|column"), glyph: "" };
  return { kind: "idle", lead: t("Paused"), glyph: "" };
}

export function viewOf(card) {
  const base = { unread: false, tone: "" };
  if (card.state === "running") return { ...base, kind: "work", lead: t("Working"), glyph: "work" };
  if (card.state === "waiting") return { ...base, ...waiting(card) };
  if (card.state === "failed") return { ...base, ...failed(card) };
  if (card.pull) return { ...base, ...pulled(card.pull) };
  return { ...base, ...resting(card) };
}

const PULLS = { OPEN: () => t("open|pull"), MERGED: () => t("merged|pull"), CLOSED: () => t("closed|pull") };
const CHECKS = { passing: () => t("checks passing"), failing: () => t("checks failing"), pending: () => t("checks pending") };

export function pullTitle(pull) {
  const state = PULLS[pull.state]?.() ?? String(pull.state).toLowerCase();
  const checks = pull.checks ? ` · ${CHECKS[pull.checks]?.() ?? pull.checks}` : "";
  return `#${pull.number} · ${state}${checks}`;
}

export function pictures(card) {
  const given = card.images?.length || 0;
  return card.items.reduce((sum, item) => sum + (item.kind === "user" ? item.images?.length || 0 : 0), given);
}

export function hueOf(id) {
  let sum = 0;
  for (const each of String(id || "")) sum = (sum * 31 + each.codePointAt(0)) % 9973;
  return HUES[sum % HUES.length];
}

export function columnsOf(cards) {
  return STAGES.map((spec) => {
    const all = cards.filter((card) => card.column === spec.id);
    const ranked = all
      .map((card, at) => ({ card, at, rank: ORDER.indexOf(viewOf(card).kind) }))
      .sort((one, two) => one.rank - two.rank || one.at - two.at)
      .map((each) => each.card);
    return { spec, count: all.length, cards: spec.id === "done" ? ranked.slice(0, SHOWN_DONE) : ranked };
  });
}

export function plannable(card, may) {
  return Boolean(may.drive && card.column === "backlog" && card.project && card.state !== "running");
}

export function droppable(card, column, may) {
  return Boolean(may.drive && card && STAGES.some((spec) => spec.id === column) && card.column !== column);
}
