export function taskStep(card, { may, waiting = false, halted = false, reviewable = false }) {
  if (!card || card.column === "done") return "";
  if (waiting) return may.approve ? "answer" : "";
  if (card.state === "running" || card.state === "waiting") return "";
  if (card.state === "failed") return may.drive && !halted ? "retry" : "";
  if (card.column === "backlog") return may.drive && card.project ? "start" : "";
  return card.column === "review" && reviewable ? "review" : "";
}

const READING = ["mark", "next", "view"];

export function reviewStep({ kind, why }, noted) {
  if (READING.includes(kind)) return kind;
  if (noted) return "send";
  return why || kind === "merged" ? "" : kind;
}
