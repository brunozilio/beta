export const WIDE = "board.wide";
export const NARROW = 700;

export function wideAt(kept, width) {
  if (width <= NARROW) return false;
  return kept !== "0";
}

export function typing(target) {
  return ["INPUT", "TEXTAREA", "SELECT"].includes(target?.tagName) || target?.isContentEditable === true;
}

export function shortcut(event) {
  if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return null;
  return { "[": "rail", c: "compose" }[event.key] ?? null;
}

export function initials(name) {
  const words = String(name || "").trim().split(/[\s._@-]+/).filter(Boolean);
  if (!words.length) return "";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[words.length - 1][0]).toUpperCase();
}

export function visible(cards, { tab, hideDone, search }) {
  const query = String(search || "").trim().toLowerCase();
  return cards.filter((item) => {
    if (tab === "issues" && item.source === "local") return false;
    if (tab === "local" && item.source !== "local") return false;
    if (hideDone && item.column === "done") return false;
    return !query || `${item.key || ""} ${item.title}`.toLowerCase().includes(query);
  });
}
