import { approvable } from "./made.js";
import { fixNow, pullNext } from "./pulls.js";

export function taskStep(card, { may, waiting = false, halted = false, reviewable = false, read = null }) {
  if (!card || card.column === "done") return "";
  if (waiting) return may.approve ? "answer" : "";
  if (card.state === "running" || card.state === "waiting") return "";
  if (card.state === "failed" && may.drive && fixNow(card)) return fixNow(card);
  if (card.state === "failed") return may.drive && !halted ? "retry" : "";
  if (approvable(card)) return may.drive ? "approve" : "";
  if (card.column === "backlog") return may.drive && card.project ? "start" : "";
  const next = pullNext(card, read);
  if (next) return may.drive && ["conflict", "checks", "merge", "review", "reopen", "close"].includes(next) ? next : "";
  return card.column === "review" && reviewable ? "review" : "";
}

const READING = ["mark", "next", "view"];

export function reviewStep({ kind }, noted, found = 0) {
  if (found > 1) return "fix";
  if (READING.includes(kind)) return kind;
  if (noted) return "send";
  return kind === "pull" ? "" : kind;
}
