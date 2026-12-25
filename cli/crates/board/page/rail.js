export const WIDE = "board.wide";
export const NARROW = 700;
export const PHONE = `(max-width: ${NARROW}px)`;

export const CHORD = 1000;
export const PLACES = { i: "inbox", b: "board", d: "dashboard", m: "engineer", s: "projects", ",": "settings" };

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

const HOPS = { ArrowRight: "task:next", ArrowLeft: "task:previous" };
const KEEPS_ARROWS = ".sel, [role='separator'], [role='slider'], [role='radiogroup'], [role='menu'], [role='listbox'], [role='dialog']";

function selects(target) {
  if (globalThis.getSelection?.()?.isCollapsed === false) return true;
  return typing(target) && !(target.value === "" && target.closest?.(".composer"));
}

function hop(event) {
  if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return null;
  return selects(event.target) || event.target?.closest?.(KEEPS_ARROWS) ? null : HOPS[event.key];
}

export function shortcut(event, since = Infinity) {
  if ((event.metaKey || event.ctrlKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "k") return event.defaultPrevented ? null : "command";
  if (event.shiftKey && HOPS[event.key]) return hop(event);
  if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return null;
  if (since < CHORD && PLACES[event.key]) return `go:${PLACES[event.key]}`;
  return { "[": "rail", "?": "help", c: "compose", n: "write", g: "chord" }[event.key] ?? null;
}

export function initials(name) {
  const words = String(name || "").trim().split(/[\s._@-]+/).filter(Boolean);
  if (!words.length) return "";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[words.length - 1][0]).toUpperCase();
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
