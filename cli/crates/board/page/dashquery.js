import { midnight, PERIODS, periodOf, rangeOf, sliceOf } from "./auditquery.js";
import { METRICS } from "./dashview.js";

const PLACE = "#/dashboard";
const DAY = /^\d{4}-\d{2}-\d{2}$/;
export const WEEK = "7";

export function readDash(hash) {
  const query = new URLSearchParams(String(hash).split("?")[1] || "");
  const [when, day, show] = ["when", "day", "show"].map((name) => query.get(name) || "");
  const known = PERIODS().some((each) => each.id === when) || rangeOf(when);
  return { squad: query.get("squad") || "", when: known ? when : WEEK, day: DAY.test(day) ? day : "", show: METRICS.includes(show) ? show : METRICS[0] };
}

export function dashHash(filter) {
  const usual = { squad: "", when: WEEK, day: "", show: METRICS[0] };
  const query = new URLSearchParams(Object.keys(usual).filter((key) => filter[key] !== usual[key]).map((key) => [key, filter[key]]));
  return `${PLACE}${query.size ? `?${query}` : ""}`;
}

export function spanOf(filter, edges, now) {
  return sliceOf(filter, edges) || periodOf(filter.when, new Date(now));
}

function shifted(at, days) {
  const day = new Date(at);
  day.setDate(day.getDate() + days);
  return day.getTime();
}

export function beforeOf({ since, until }, now) {
  const end = Math.min(until ?? now, now);
  if (since === undefined || since >= end) return null;
  const days = Math.round((midnight(end - 1, 1) - midnight(since)) / 86400000);
  return { since: shifted(since, -days), until: shifted(end, -days), days };
}

export function monthOf(now) {
  const day = new Date(now);
  return { since: new Date(day.getFullYear(), day.getMonth(), 1).getTime() };
}

export function costPath(squad, { since, until }, edges = [], work = false) {
  const query = new URLSearchParams({ tasks: "1" });
  if (work) query.set("work", "1");
  if (squad) query.set("squad", squad);
  if (since !== undefined) query.set("since", String(Math.max(0, since)));
  if (until !== undefined) query.set("until", String(Math.max(0, until)));
  if (edges.length) query.set("edges", edges.join(","));
  return `/api/usage?${query}`;
}
