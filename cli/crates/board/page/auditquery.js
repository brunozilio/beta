import { language, t } from "./words.js";

export const KEYS = ["who", "did", "via", "outcome"];
export const USUAL = "30";
export const BY = ["people", "agents", "all"];
const DAYS = 100;
const WEEKS = 100;
const MONTHS = 119;
const RANGE = /^(\d{4}-\d{2}-\d{2})?_(\d{4}-\d{2}-\d{2})?$/;
const DAY = /^\d{4}-\d{2}-\d{2}$/;

export const PERIODS = () => [
  { id: "today", name: t("Today"), days: 1 },
  { id: "7", name: t("Last 7 days"), days: 7 },
  { id: USUAL, name: t("Last 30 days"), days: 30 },
  { id: "all", name: t("All time"), days: 0 },
];

export function midnight(day, shift = 0) {
  const at = new Date(day);
  at.setHours(0, 0, 0, 0);
  at.setDate(at.getDate() + shift);
  return at.getTime();
}

function dayOf(text) {
  const [year, month, day] = String(text || "").split("-").map(Number);
  return year && month && day ? new Date(year, month - 1, day) : null;
}

export function dateOf(at) {
  const day = new Date(at);
  const two = (part) => String(part).padStart(2, "0");
  return `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`;
}

export function rangeOf(when) {
  const found = String(when).match(RANGE);
  return found && (found[1] || found[2]) ? { from: found[1] || "", to: found[2] || "" } : null;
}

export function readFilter(hash) {
  const query = new URLSearchParams(String(hash).split("?")[1] || "");
  const when = query.get("when") || USUAL;
  const known = PERIODS().some((each) => each.id === when) || rangeOf(when);
  const day = query.get("day") || "";
  const by = query.get("by");
  return { words: query.get("q") || "", by: BY.includes(by) ? by : BY[0], ...Object.fromEntries(KEYS.map((key) => [key, query.get(key) || ""])), when: known ? when : USUAL, day: DAY.test(day) ? day : "" };
}

export function filterQuery(filter) {
  const query = new URLSearchParams();
  if (filter.words.trim()) query.set("q", filter.words.trim());
  for (const key of KEYS) if (filter[key]) query.set(key, filter[key]);
  if (filter.by !== BY[0]) query.set("by", filter.by);
  if (filter.when !== USUAL) query.set("when", filter.when);
  if (filter.day) query.set("day", filter.day);
  return String(query);
}

export function periodOf(when, now = new Date()) {
  const range = rangeOf(when);
  if (range) return { since: range.from ? midnight(dayOf(range.from)) : undefined, until: range.to ? midnight(dayOf(range.to), 1) : undefined };
  const days = PERIODS().find((each) => each.id === when)?.days;
  return days ? { since: midnight(now, 1 - days) } : {};
}

export function measured(when) {
  return when === "all" || Boolean(rangeOf(when));
}

export function edgesOf(when, oldest, now = new Date()) {
  const { since, until } = periodOf(when, now);
  const known = oldest ?? now;
  const from = midnight(measured(when) ? Math.max(since ?? 0, known) : since);
  const end = Math.max(Math.min(until ?? Infinity, midnight(now, 1)), midnight(from, 1));
  const days = Math.round((end - from) / 86400000);
  if (days < 2) return [];
  const edges = [];
  if (days <= DAYS || days <= WEEKS * 7) for (let at = from; at < end; at = midnight(at, days <= DAYS ? 1 : 7)) edges.push(at);
  else {
    const first = new Date(from);
    for (let step = 0, at = from; at < end && step < MONTHS; step++, at = new Date(first.getFullYear(), first.getMonth() + step, 1).getTime()) edges.push(at);
  }
  return [...edges, end];
}

export function sliceOf(filter, edges) {
  const at = filter.day ? edges.findIndex((edge) => dateOf(edge) === filter.day) : -1;
  return at >= 0 && at < edges.length - 1 ? { since: edges[at], until: edges[at + 1] } : null;
}

function asked(filter, span) {
  const query = new URLSearchParams({ q: filter.words.trim() });
  for (const key of KEYS) if (filter[key]) query.set(key, filter[key]);
  if (filter.by !== "all") query.set("by", filter.by);
  if (span.since !== undefined) query.set("since", String(Math.max(0, span.since)));
  if (span.until !== undefined) query.set("until", String(Math.max(0, span.until)));
  return query;
}

export function pagePath(filter, span, before) {
  const query = asked(filter, span);
  if (before) query.set("before", String(before));
  return `/api/audit?${query}`;
}

export function countsPath(filter, span, edges, now = new Date()) {
  const query = asked(filter, span);
  query.set("counts", "1");
  if (edges.length) query.set("edges", edges.join(","));
  query.set("periods", PERIODS().map((each) => (each.days ? midnight(now, 1 - each.days) : 0)).sort((a, b) => a - b).join(","));
  return `/api/audit?${query}`;
}

export function periodCounts(told) {
  const [all, month, week, today] = told?.periods || [];
  return { all, [USUAL]: month, 7: week, today };
}

export function spanName(edges, at) {
  const day = new Intl.DateTimeFormat(language(), { day: "numeric", month: "short", year: new Date(edges[at]).getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
  const last = midnight(edges[at + 1], -1);
  return last <= edges[at] ? day.format(edges[at]) : day.formatRange(edges[at], last);
}

export function periodName(when) {
  const range = rangeOf(when);
  if (!range) return PERIODS().find((each) => each.id === when)?.name || "";
  const day = new Intl.DateTimeFormat(language(), { dateStyle: "medium" });
  return [range.from, range.to].map((each) => (each ? day.format(dayOf(each)) : "…")).join(" – ");
}

export function narrowed(filter) {
  return Boolean(filter.words.trim() || filter.day || filter.by !== BY[0] || filter.when !== USUAL || KEYS.some((key) => filter[key]));
}
