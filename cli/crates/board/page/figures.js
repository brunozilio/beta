import { language } from "./words.js";

const OWN = new Set(["at", "id", "name", "did", "role", "via", "session", "project", "workspace"]);

export function figure(count) {
  return new Intl.NumberFormat(language(), { notation: "compact", maximumFractionDigits: 1 }).format(count);
}

export function whenOf(at, now = new Date()) {
  const when = new Date(at);
  if (Number.isNaN(when.getTime())) return String(at);
  const today = when.toDateString() === now.toDateString();
  return new Intl.DateTimeFormat(language(), today ? { timeStyle: "short" } : { dateStyle: "medium", timeStyle: "short" }).format(when);
}

export function outcomeOf(card) {
  const last = [...(card?.items || [])].reverse().find((item) => item.kind === "error" || item.kind === "console");
  return last ? { text: last.text, error: last.kind === "error" } : null;
}

export function detailsOf(line) {
  return Object.entries(line)
    .filter(([name]) => !OWN.has(name))
    .map(([name, value]) => (name === "command" || name === "tool" ? String(value) : `${name}: ${value}`))
    .join(" · ");
}
