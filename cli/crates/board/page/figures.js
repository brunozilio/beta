import { language, t } from "./words.js";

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

const SPANS = [
  ["day", 86_400_000],
  ["hour", 3_600_000],
  ["minute", 60_000],
];

export function inOf(at, now = Date.now()) {
  const left = new Date(at).getTime() - now;
  if (Number.isNaN(left)) return String(at);
  const [unit, size] = SPANS.find(([, each]) => left >= each) || SPANS[2];
  return new Intl.RelativeTimeFormat(language(), { numeric: "auto" }).format(Math.max(1, Math.round(left / size)), unit);
}

export function agoOf(at, now = Date.now()) {
  const past = now - at;
  const [unit, size] = SPANS.find(([, each]) => past >= each) || SPANS[2];
  return past < SPANS[2][1] ? t("now") : new Intl.RelativeTimeFormat(language(), { numeric: "auto" }).format(-Math.round(past / size), unit);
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
