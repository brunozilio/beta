import { questionOf } from "./asking.js";
import { delivering, eventOf, finishing, fixingOf, pullNext, readingNow, troubleOf } from "./pulls.js";
import { placeOf, placeSaid, queued, resumed } from "./lanes.js";
import { awaited, made } from "./made.js";
import { asks, broke, found, merges, troubles } from "./reason.js";
import { settled } from "./stays.js";
import { waitsOn } from "./waiting.js";
import { t } from "./words.js";

export const STAGES = [
  { id: "backlog", stage: "brief", name: () => t("Brief") },
  { id: "planning", stage: "plan", name: () => t("Plan|stage") },
  { id: "working", stage: "build", name: () => t("Build") },
  { id: "review", stage: "review", name: () => t("Review|column") },
  { id: "done", stage: "shipped", name: () => t("Shipped") },
];

export const FILLED = { brief: 0, plan: 0, build: 0.5, review: 0.75, delivery: 0.9, shipped: 1 };

const SHOWN_DONE = 20;
export const HUES = [330, 210, 265, 150, 25, 185];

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
    if (asked?.ask === "question") return questionOf(card, asked);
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

function waitsHere(kind, glyph, { lead, why = lead }) {
  return { kind, lead, why, glyph, needs: true, dated: false };
}

function troubled(card, who) {
  const kind = troubleOf(card);
  if (!kind || !delivering(card) || fixingOf(card)) return null;
  const told = troubles(kind, eventOf(card, kind));
  return who && waitsOn(card, { kind }, who) ? waitsHere("fail", "fail", told) : { kind: "fail", lead: told.lead, glyph: "pull", tone: "failing" };
}

function waiting(card, who) {
  const pending = card.items.find((item) => item.status === "pending" && (item.kind === "dialog" || item.kind === "ask"));
  const asked = pending?.kind === "ask" ? pending.ask : pending ? "dialog" : "plan";
  const glyph = asked === "question" ? "ask" : "wait";
  if (who && !waitsOn(card, { kind: asked }, who)) return asked === "plan" ? { kind: "idle", lead: t("Plan ready"), glyph: "" } : { kind: "idle", lead: t("Asked"), glyph };
  return waitsHere("need", glyph, asks(pending, card.worktree));
}

function failed(card, who) {
  const error = card.items.some((item) => item.kind === "error");
  if (who && waitsOn(card, { kind: "failed" }, who)) return waitsHere("fail", error ? "fail" : "stop", broke(card));
  return error ? { kind: "fail", lead: t("Failed|state"), glyph: "fail" } : { kind: "fail", lead: t("Stopped|state"), glyph: "stop" };
}

export function pulled(pull) {
  if (pull.state === "MERGED") return { kind: "idle", lead: t("Merged"), glyph: "merged", tone: "merged" };
  if (pull.state === "CLOSED") return { kind: "idle", lead: t("Closed"), glyph: "closed", tone: "closed" };
  if (pull.checks === "failing") return { kind: "idle", lead: t("Checks failing"), glyph: "pull", tone: "failing" };
  if (pull.checks === "pending") return { kind: "idle", lead: t("Checks running"), glyph: "pull", tone: "pending" };
  return { kind: "idle", lead: t("In review"), glyph: "pull", tone: "passing" };
}

function presented(card, who) {
  const ready = awaited(card) === "approve";
  const lead = ready ? t("Ready to approve") : t("Needs your answer");
  return who && waitsOn(card, { kind: "result" }, who) ? waitsHere("need", ready ? "wait" : "ask", { lead }) : { kind: "idle", lead, glyph: "" };
}

function resting(card) {
  if (card.column === "backlog") return { kind: "idle", lead: t("Draft"), glyph: "draft" };
  if (card.column === "review") return { kind: "idle", lead: t("In review"), glyph: "" };
  if (card.column === "done") return { kind: "idle", lead: t("Done|column"), glyph: "" };
  return { kind: "idle", lead: t("Paused"), glyph: "" };
}

function undelivered(card, who) {
  const lead = t("Pull request not opened");
  return who && waitsOn(card, { kind: "pull" }, who) ? waitsHere("fail", "fail", { lead }) : { kind: "fail", lead, glyph: "fail" };
}

function reviewing(card, who) {
  const ready = card.column === "review" && ["review", "merge"].includes(pullNext(card));
  return Boolean(who && ready && waitsOn(card, { kind: "review" }, who));
}

export function viewOf(card, who) {
  const base = { needs: false, why: "", tone: "", dated: true };
  if (queued(card)) return { ...base, dated: false, kind: "line", lead: placeSaid(card), glyph: "" };
  if (resumed(card)) return { ...base, kind: "work", lead: t("Resumed, working"), glyph: "work" };
  if (card.state === "running" || finishing(card)) return { ...base, kind: "work", lead: made(card) ? t("Creating") : t("Working"), glyph: "work" };
  if (card.state === "waiting") return { ...base, ...waiting(card, who) };
  if (card.state === "failed") return { ...base, ...failed(card, who) };
  if (awaited(card)) return { ...base, ...presented(card, who) };
  if (readingNow(card)) return { ...base, kind: "work", lead: t("Reading the changes…"), glyph: "work" };
  const trouble = card.pull && troubled(card, who);
  if (trouble) return { ...base, ...trouble };
  const next = pullNext(card);
  if (next === "opening") return { ...base, kind: "work", lead: t("Opening…"), glyph: "work" };
  if (next === "reopen") return { ...base, ...undelivered(card, who) };
  if (reviewing(card, who)) return { ...base, ...waitsHere("need", "wait", next === "merge" ? merges(card.pull) : found(card)) };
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

export function columnsOf(given, who) {
  return STAGES.map((spec) => {
    const all = settled(given.filter((card) => card.column === spec.id));
    const needing = all.filter((card) => viewOf(card, who).needs);
    const calm = all.filter((card) => !needing.includes(card));
    const line = calm.filter(queued).sort((one, two) => placeOf(one) - placeOf(two));
    const cards = [...needing, ...calm.filter((card) => !queued(card)), ...line];
    return { spec, count: all.length, needs: needing.length, cards: spec.id === "done" ? cards.slice(0, SHOWN_DONE) : cards };
  });
}

export function droppable(card, column, may) {
  return Boolean(may.drive && card && STAGES.some((spec) => spec.id === column) && card.column !== column);
}

export const PRIORITIES = [
  { id: "none", label: () => t("No priority") },
  { id: "urgent", label: () => t("Urgent") },
  { id: "high", label: () => t("High|priority") },
  { id: "medium", label: () => t("Medium|priority") },
  { id: "low", label: () => t("Low|priority") },
];

const BARS = { high: 3, medium: 2, low: 1 };
const URGENT =
  "M4.9 1.5h6.2a3.4 3.4 0 0 1 3.4 3.4v6.2a3.4 3.4 0 0 1-3.4 3.4H4.9a3.4 3.4 0 0 1-3.4-3.4V4.9a3.4 3.4 0 0 1 3.4-3.4Z" +
  "M8 3.5a.9.9 0 0 1 .9.9v4.3a.9.9 0 0 1-1.8 0V4.4A.9.9 0 0 1 8 3.5Z" +
  "M8 10.25a1.05 1.05 0 1 1 0 2.1a1.05 1.05 0 1 1 0-2.1Z";

export function priorityOf(card) {
  return PRIORITIES.some((each) => each.id === card?.priority) ? card.priority : "none";
}

export const priorityTip = (card) => (card.priorityBy === "agent" ? t("Suggested priority") : t("Priority"));

export function priorityName(level) {
  return (PRIORITIES.find((each) => each.id === level) || PRIORITIES[0]).label();
}

export function priorityMarkup(level) {
  if (level === "urgent") return `<path d="${URGENT}" fill-rule="evenodd"/>`;
  if (!BARS[level]) return [2, 6.5, 11].map((x) => `<rect x="${x}" y="7.2" width="3" height="1.6" rx="0.8"/>`).join("");
  const lit = BARS[level];
  return [
    [2, 9, 5],
    [6.5, 6, 8],
    [11, 3, 11],
  ]
    .map(([x, y, height], at) => `<rect x="${x}" y="${y}" width="3" height="${height}" rx="1"${at < lit ? "" : ' opacity="0.3"'}/>`)
    .join("");
}

export const AGENT = "agent";

export function isAgent(person) {
  return person?.id === AGENT;
}

function squadMembers({ projects = [], squad = "" }) {
  const found = projects.find((each) => each.id === squad);
  return Array.isArray(found?.members) && found.members.length ? found.members : null;
}

export function teamOf(now, { people = [], ...rest } = {}) {
  const members = squadMembers(rest);
  const listed = people.filter((each) => each.id && each.name && !isAgent(each) && (!members || members.includes(each.id)));
  const held = now?.name && !isAgent(now) && !listed.some((each) => each.id === now.id);
  return held ? [...listed, { id: now.id || "", name: now.name }] : listed;
}

export function shownPerson(card) {
  const assignee = card?.assignee?.name ? card.assignee : null;
  if (assignee) return { person: assignee, assigned: true };
  return { person: card?.owner?.name ? card.owner : null, assigned: false };
}
