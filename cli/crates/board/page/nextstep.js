export function taskStep(card, { may, waiting = false, halted = false, reviewable = false }) {
  if (!card || card.column === "done") return "";
  if (waiting) return may.approve ? "answer" : "";
  if (card.state === "running" || card.state === "waiting") return "";
  if (card.state === "failed") return may.drive && !halted ? "retry" : "";
  if (card.column === "backlog") return may.drive && card.project ? "start" : "";
  return card.column === "review" && reviewable ? "review" : "";
}

export function reviewStep({ left, here, notes, sendable, pull, deliverable, mergeable }) {
  if (left) return here === null ? "" : here ? "next" : "mark";
  if (notes && sendable) return "send";
  if (!pull) return deliverable ? "deliver" : "";
  return mergeable ? "merge" : "";
}
