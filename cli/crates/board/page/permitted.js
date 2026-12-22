import { whenOf } from "./figures.js";
import { t } from "./words.js";

const PLAIN = new Set(["", "yes"]);
const REFUSED = new Set(["no", "instead"]);
const settled = (item) => !item.from && item.kind === "ask" && item.ask === "permission" && (item.status === "answered" || item.status === "expired");

function targetOf(name, input) {
  const { command, code, file_path: file, notebook_path: notebook } = input || {};
  return `${name}\n${command ?? code ?? file ?? notebook ?? JSON.stringify(input || {})}`;
}

export function permitted(items) {
  const found = new Map();
  const own = items.map((item) => (item.kind === "tool" ? targetOf(item.name, item.input) : ""));
  items.forEach((ask, index) => {
    if (!settled(ask)) return;
    const wanted = targetOf(ask.tool, ask.input);
    const free = (tool, at) => own[at] === wanted && !found.has(tool.id);
    const tool = items.slice(0, index).findLast(free) || items.slice(index + 1).find((item, at) => free(item, index + 1 + at));
    if (tool) found.set(tool.id, ask);
  });
  return found;
}

export const refused = (ask) => ask.status === "expired" || REFUSED.has(ask.choice);

export const spoken = (ask) => refused(ask) || !PLAIN.has(ask.choice || "");

export function wordsOf(ask) {
  if (ask.status === "expired") return t("Not answered");
  return ask.answer || t("Answered");
}

export function detailOf(ask) {
  return [wordsOf(ask), ask.by?.name, ask.settled ? whenOf(ask.settled) : ""].filter(Boolean).join(" · ");
}

const LEAD = /^\s*cd\s+(?:"([^"]+)"|'([^']+)'|(\S+?))\s*(?:&&|;|\n)\s*(?=\S)/;

export function within(command, root) {
  const text = String(command ?? "");
  const found = root ? text.match(LEAD) : null;
  if (!found) return text;
  const folder = found[1] || found[2] || found[3];
  return folder === root || folder.startsWith(`${root}/`) ? text.slice(found[0].length) : text;
}
