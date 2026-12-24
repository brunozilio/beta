import { brandName } from "./logos.js";
import { made } from "./made.js";
import { doubts } from "./pulls.js";
import { many, t } from "./words.js";

const WHOLE = 400;
const COMMANDS = { Bash: "command", REPL: "code" };
const EDITS = new Set(["Edit", "MultiEdit", "NotebookEdit"]);

function flat(text) {
  const line = String(text ?? "").replace(/\s+/g, " ").trim();
  return line.length > WHOLE ? `${line.slice(0, WHOLE - 1)}…` : line;
}

function permitted({ tool, input }) {
  const command = flat(input?.[COMMANDS[tool]]);
  if (command) return { lead: t("Allow a command"), why: t("Run {}", command) };
  const path = flat(input?.file_path ?? input?.notebook_path);
  const base = path.split("/").pop();
  if (path && EDITS.has(tool)) return { lead: t("Edit {}", base), why: t("Edit {}", path) };
  if (path && tool === "Write") return { lead: t("Create {}", base), why: t("Create {}", path) };
  return { lead: t("Allow {}", tool || "") };
}

export function asks(pending) {
  if (!pending) return { lead: t("Approve the plan") };
  if (pending.kind === "dialog") return { lead: flat(pending.dialog?.title) || t("Needs your answer") };
  if (pending.ask === "permission") return permitted(pending);
  if (pending.ask === "review") return { lead: t("Review the changes") };
  const lead = t("Answer a question");
  const question = flat(pending.questions?.[0]?.text);
  return { lead, why: question ? `${lead}: ${question}` : lead };
}

export function reviews(card) {
  const { additions = card.added, deletions = card.removed, number } = card.pull || {};
  const counted = Number.isFinite(additions) && Number.isFinite(deletions);
  const lead = t("Review the changes");
  const whole = counted ? t("Review +{} −{}", additions, deletions) : lead;
  return { lead, why: number ? `${whole} · #${number}` : whole };
}

export const unsettled = (card) => Boolean(doubts(card) || (card.gate && card.opinion?.state === "failed"));

export function found(card) {
  const count = doubts(card);
  if (count) return { lead: many("{} finding", "{} findings", count) };
  if (card.gate && card.opinion?.state === "failed") return { lead: t("Reading failed") };
  return reviews(card);
}

export function merges(pull) {
  const lead = t("Merge #{}", pull.number);
  return { lead };
}

export function troubles(kind, event) {
  const names = (event?.checks || []).map((check) => check.name).join(", ");
  if (kind === "conflict") return { lead: t("Conflict with {}", event?.base || t("the base")) };
  return { lead: names ? t("Failing: {}", flat(names)) : t("Checks failing") };
}

export function needed(card) {
  if (card.needs === "model") return t("Choose a model");
  return card.needs ? t("{} is disconnected", brandName(card.needs.replace(/^account:/, ""))) : "";
}

const FAILED = { planning: () => t("Plan failed"), working: () => t("Build failed") };

export function broke(card) {
  const needs = needed(card);
  if (needs) return { lead: needs, why: needs };
  const error = flat(card.items.findLast((item) => item.kind === "error")?.text);
  if (!error) return { lead: t("Stopped|state") };
  const lead = (!made(card) && FAILED[card.column]?.()) || t("Failed|state");
  return { lead, why: `${lead}: ${error}` };
}
