import { t } from "./words.js";

export const FIXES = { conflict: () => t("Resolve conflict"), checks: () => t("Fix the check") };
const shorter = (base) => String(base || "").replace(/^origin\//, "");

export function pullsOf(card) {
  const trees = (Array.isArray(card?.trees) ? card.trees : []).filter((tree) => tree?.pull);
  if (trees.length) return trees.map((tree) => ({ ...tree.pull, repo: trees.length > 1 ? tree.name || "" : "", base: shorter(tree.base) }));
  return card?.pull ? [{ ...card.pull, repo: "", base: shorter(card.base) }] : [];
}

export const isOpen = (pull) => pull?.state === "OPEN";
export const conflicted = (pull) => isOpen(pull) && pull.mergeable === "CONFLICTING";
export const failing = (pull) => isOpen(pull) && pull.checks === "failing";

export function merged(card) {
  const pulls = pullsOf(card);
  return pulls.length > 0 && pulls.every((pull) => pull.state === "MERGED");
}

export const settled = (card) => merged(card) || (card?.column === "done" && !pullsOf(card).length);

export function troubleOf(card) {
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

export const delivering = (card) => card?.column === "review" && pullsOf(card).some(isOpen);

export const readingNow = (card) => card?.state === "idle" && card.opinion?.state === "running";

export function cleared(card) {
  const { opinion, gate } = card;
  if (opinion?.state !== "done" || opinion.print !== gate?.print) return false;
  return !opinion.left && !opinion.skipped?.length && (opinion.findings || []).every((each) => each.state === "ignored");
}

export function doubts(card) {
  const { opinion, gate } = card;
  if (opinion?.state !== "done" || opinion.print !== gate?.print) return 0;
  return (opinion.findings || []).filter((each) => each.state !== "ignored").length;
}

export function passed(card, read = null) {
  if (read?.all && read.done >= read.all) return true;
  if (card.gate) {
    if (card.gate.print && (card.gate.done === card.gate.print || cleared(card))) return true;
  } else if ((card.items || []).some((item) => item.kind === "pull" && item.event === "opened" && item.by)) return true;
  return pullsOf(card).some((pull) => (pull.reviews || []).some((review) => review.state === "APPROVED"));
}

export const inReview = (card) => delivering(card) && Boolean(card.gate) && !passed(card);

export function pullNext(card, read = null) {
  const open = pullsOf(card).filter(isOpen);
  if (!open.length) return "";
  if (fixingOf(card)) return "fixing";
  const trouble = troubleOf(card);
  if (trouble) return trouble;
  if (card.state === "running" || card.state === "waiting") return "busy";
  if (open.some((pull) => pull.checks === "pending")) return "pending";
  if (open.some((pull) => pull.mergeable === "UNKNOWN")) return "unknown";
  if (passed(card, read)) return "merge";
  return card.gate && readingNow(card) ? "reading" : "review";
}

export function failedNames(pull) {
  return (pull.checkList || []).filter((check) => check.state === "failed");
}

export const finishing = (card) => card?.state === "idle" && Boolean(card.due || card.starting);

const TURNS = new Set(["user", "verdict", "result", "error"]);

export function pullDue(card) {
  if (card?.column !== "working" || card.state !== "idle" || card.planState !== "accepted" || finishing(card)) return false;
  if (!card.worktree || !(card.trees ? card.trees.length : card.repo) || pullsOf(card).length) return false;
  if ((card.jobs || []).some((job) => job.state === "running")) return false;
  const changed = Number(card.added) + Number(card.removed) > 0;
  return changed && (card.items || []).findLast((item) => TURNS.has(item.kind))?.kind === "result";
}
