export const WIDE = "board.wide";
export const NARROW = 700;
export const PHONE = `(max-width: ${NARROW}px)`;

export const CHORD = 1000;
export const PLACES = { i: "inbox", b: "board", s: "projects", ",": "settings" };

export function wideAt(kept, width) {
  return width > NARROW && kept === "1";
}

export function onPhone() {
  return window.matchMedia(PHONE).matches;
}

export function typing(target) {
  return ["INPUT", "TEXTAREA", "SELECT"].includes(target?.tagName) || target?.isContentEditable === true;
}

const STEERING = new Set(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Escape", "Enter", "Home", "End"]);

export function steersItself(key, target) {
  return STEERING.has(key) && Boolean(target?.closest?.(".changes, .sel, [role='separator']"));
}

export function shortcut(event, since = Infinity) {
  if ((event.metaKey || event.ctrlKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "k") return event.defaultPrevented ? null : "command";
  if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return null;
  if (since < CHORD && PLACES[event.key]) return `go:${PLACES[event.key]}`;
  return { "[": "rail", c: "compose", n: "write", g: "chord" }[event.key] ?? null;
}

export function initials(name) {
  const words = String(name || "").trim().split(/[\s._@-]+/).filter(Boolean);
  if (!words.length) return "";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[words.length - 1][0]).toUpperCase();
}

export function visible(cards, { hideDone, search }) {
  const query = String(search || "").trim().toLowerCase();
  return cards.filter((item) => {
    if (hideDone && item.column === "done") return false;
    return !query || `${item.key || ""} ${item.title}`.toLowerCase().includes(query);
  });
}

export function found(items, query) {
  const words = String(query || "").trim().toLowerCase();
  if (!words) return items;
  return items.filter((item) => `${item.label} ${item.key || ""} ${item.group}`.toLowerCase().includes(words));
}

export function grouped(items) {
  const groups = [];
  for (const item of items) {
    const last = groups[groups.length - 1];
    if (last?.label === item.group) last.items.push(item);
    else groups.push({ label: item.group, items: [item] });
  }
  return groups;
}
