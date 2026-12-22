const SLIDE = { duration: 250, easing: "cubic-bezier(0.23, 1, 0.32, 1)" };

export function asideOf(card, doc) {
  if (!card) return "";
  if (card.worktree && doc.diff) return "files";
  if (card.worktree && doc.diff === null && (doc.diffError || Number(card.added) + Number(card.removed) > 0)) return "files";
  return card.pull ? "facts" : "";
}

function choices(store) {
  try {
    const read = JSON.parse(store.getItem(KEPT) || "[]");
    return Array.isArray(read) ? read.filter(Array.isArray) : [];
  } catch {
    return [];
  }
}

export function slideIn({ inner, side, still }, show) {
  const before = inner.getBoundingClientRect().left;
  show();
  if (still) return;
  const moved = before - inner.getBoundingClientRect().left;
  if (moved) inner.animate([{ transform: `translateX(${moved}px)` }, { transform: "none" }], SLIDE);
  side.animate([{ opacity: 0, transform: "translateX(16px)" }, { opacity: 1, transform: "none" }], SLIDE);
}
