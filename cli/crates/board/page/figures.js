import { language } from "./words.js";

const OWN = new Set(["at", "id", "name", "did", "role", "via", "session", "project", "workspace"]);

export function figure(count) {
  return new Intl.NumberFormat(language(), { notation: "compact", maximumFractionDigits: 1 }).format(count);
}

export function countOf(count) {
  return new Intl.NumberFormat(language()).format(count);
}

export function hourOf(at) {
  return new Intl.DateTimeFormat(language(), { hour: "2-digit", minute: "2-digit" }).format(new Date(at));
}

export function whenOf(at, now = new Date()) {
  const when = new Date(at);
  if (Number.isNaN(when.getTime())) return String(at);
  const today = when.toDateString() === now.toDateString();
  return new Intl.DateTimeFormat(language(), today ? { timeStyle: "short" } : { dateStyle: "medium", timeStyle: "short" }).format(when);
}

export function clockOf(at, now = new Date()) {
  const when = new Date(at);
  if (!at || Number.isNaN(when.getTime())) return "";
  const today = when.toDateString() === now.toDateString();
  return new Intl.DateTimeFormat(language(), today ? { timeStyle: "short" } : { day: "numeric", month: "short" }).format(when);
}

export function untilOf(at, now = new Date()) {
  const when = new Date(at);
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  if (when.toDateString() === now.toDateString()) return hourOf(at);
  if (when.toDateString() === tomorrow.toDateString()) return `${new Intl.RelativeTimeFormat(language(), { numeric: "auto" }).format(1, "day")}, ${hourOf(at)}`;
  return new Intl.DateTimeFormat(language(), { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).format(when);
}

export function detailsOf(line) {
  return Object.entries(line)
    .filter(([name]) => !OWN.has(name))
    .map(([name, value]) => (name === "command" || name === "tool" ? String(value) : `${name}: ${value}`))
    .join(" · ");
}
