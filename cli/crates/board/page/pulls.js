import { t } from "./words.js";

export const FIXES = { conflict: () => t("Resolve conflict"), checks: () => t("Fix the check") };
const shorter = (base) => String(base || "").replace(/^origin\//, "");

export function pullsOf(card) {
  const trees = (Array.isArray(card?.trees) ? card.trees : []).filter((tree) => tree?.pull);
  if (trees.length) return trees.map((tree) => ({ ...tree.pull, repo: trees.length > 1 ? tree.name || "" : "", base: shorter(tree.base) }));
  return card?.pull ? [{ ...card.pull, repo: "", base: shorter(card.base) }] : [];
}

export function lapOf(card) {
  const items = card.items || [];
  const at = card.lap ? items.findIndex((item) => item.id === card.lap) : -1;
  return items.slice(at + 1);
}

export const isOpen = (pull) => pull?.state === "OPEN";
export const conflicted = (pull) => isOpen(pull) && pull.mergeable === "CONFLICTING";
export const failing = (pull) => isOpen(pull) && pull.checks === "failing";

export function merged(card) {
  const pulls = pullsOf(card);
  return pulls.length > 0 && pulls.every((pull) => pull.state === "MERGED");
}

export const settled = (card) => merged(card) || (card?.column === "done" && !pullsOf(card).length);

export function emptied(card) {
  const left = pullsOf(card).filter((pull) => pull.state !== "MERGED");
  return left.length > 0 && left.every((pull) => pull.files === 0);
}

export const hollow = (card) => delivering(card) && emptied(card) && pullsOf(card).some(isOpen) && !card.gate?.failed;

export function troubleOf(card) {
  if (hollow(card)) return "";
  const pulls = pullsOf(card);
  if (pulls.some(conflicted)) return "conflict";
  return pulls.some(failing) ? "checks" : "";
}

export const fixNow = (card) => (FIXES[pullNext(card)] ? pullNext(card) : "");

export function sentBack(card) {
  return card?.column === "planning" && pullsOf(card).some(isOpen) && card.items.some((item) => item.kind === "verdict" && item.approved);
}

export function eventOf(card, kind) {
  const event = kind === "conflict" ? "conflict" : "checksFailed";
  return (card.items || []).findLast((item) => item.kind === "pull" && item.event === event && !item.settled) || null;
}

export function fixingOf(card) {
  return card?.state === "failed" ? "" : card?.fixing?.what || "";
}

export const unopened = (card) => card?.column === "review" && Boolean(card.gate) && !pullsOf(card).length;

export const delivering = (card) => card?.column === "review" && (unopened(card) || pullsOf(card).some(isOpen));

export const readingNow = (card) => card?.state === "idle" && card.opinion?.state === "running";

export function readingSaid(opinion) {
  const { part = 1, parts = 1 } = opinion || {};
  return parts > 1 ? t("Reading part {} of {}…", part, parts) : t("Reading the changes…");
}

export function cleared(card) {
  const { opinion, gate } = card;
  if (opinion?.state !== "done" || opinion.print !== gate?.print) return false;
  return !opinion.left && !opinion.skipped?.length && (opinion.findings || []).every((each) => each.state === "ignored");
}

export function calls(card) {
  const { opinion, gate } = card;
  return opinion?.state === "done" && opinion.print === gate?.print && Boolean(opinion.risk?.needs);
}

export function doubts(card) {
  const { opinion, gate } = card;
  if (opinion?.state !== "done" || opinion.print !== gate?.print) return 0;
  return (opinion.findings || []).filter((each) => each.state !== "ignored").length;
}

export function passed(card, read = null) {
  if (read?.all && read.done >= read.all && !unopened(card)) return true;
  if (card.gate) {
    if (card.gate.print && (card.gate.done === card.gate.print || (cleared(card) && (unopened(card) || !calls(card))))) return true;
  } else if ((card.items || []).some((item) => item.kind === "pull" && item.event === "opened" && item.by)) return true;
  return pullsOf(card).some((pull) => (pull.reviews || []).some((review) => review.state === "APPROVED"));
}

export const inReview = (card) => delivering(card) && (hollow(card) || (Boolean(card.gate) && !passed(card)));

function beforeOpening(card) {
  if (!card.gate.print) return "busy";
  if (passed(card)) return "opening";
  return readingNow(card) ? "reading" : "review";
}

const going = new Set();

export function goes(id, on) {
  if (on) going.add(id);
  else going.delete(id);
}

export function pullNext(card, read = null) {
  if (going.has(card?.id) || card?.gate?.step) return "opening";
  const pulls = pullsOf(card);
  const open = pulls.filter(isOpen);
  const missing = card.column === "review" && Boolean(card.gate?.failed);
  if (!open.length && !missing && !unopened(card)) return "";
  if (fixingOf(card)) return "fixing";
  if (hollow(card)) return card.state === "running" || card.state === "waiting" ? "busy" : "close";
  const trouble = troubleOf(card);
  if (trouble) return trouble;
  if (card.state === "running" || card.state === "waiting") return "busy";
  if (missing && (pulls.length || passed(card))) return "reopen";
  if (unopened(card)) return beforeOpening(card);
  if (open.some((pull) => pull.checks === "pending")) return "pending";
  if (open.some((pull) => pull.mergeable === "UNKNOWN")) return "unknown";
  if (passed(card, read)) return "merge";
  return card.gate && readingNow(card) ? "reading" : "review";
}

export function failedNames(pull) {
  return (pull.checkList || []).filter((check) => check.state === "failed");
}

export const finishing = (card) => card?.state === "idle" && Boolean(card.due || card.starting);
