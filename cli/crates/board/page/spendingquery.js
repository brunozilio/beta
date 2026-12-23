import { edgesOf, PERIODS, periodOf, rangeOf, sliceOf, USUAL } from "./auditquery.js";

export const KEYS = ["who", "squad", "account", "model"];
export const NONE = "-";
const DAY = /^\d{4}-\d{2}-\d{2}$/;

export function readUsage(hash) {
  const query = new URLSearchParams(String(hash).split("?")[1] || "");
  const when = query.get("when") || USUAL;
  const known = PERIODS().some((each) => each.id === when) || rangeOf(when);
  const day = query.get("day") || "";
  return { ...Object.fromEntries(KEYS.map((key) => [key, query.get(key) || ""])), when: known ? when : USUAL, day: DAY.test(day) ? day : "" };
}

export function usageQuery(filter) {
  const query = new URLSearchParams();
  for (const key of KEYS) if (filter[key]) query.set(key, filter[key]);
  if (filter.when !== USUAL) query.set("when", filter.when);
  if (filter.day) query.set("day", filter.day);
  return String(query);
}

export function usagePath(filter, edges, now = new Date()) {
  const span = sliceOf(filter, edges) || periodOf(filter.when, now);
  const query = new URLSearchParams();
  for (const key of KEYS) if (filter[key]) query.set(key, filter[key]);
  if (span.since !== undefined) query.set("since", String(Math.max(0, span.since)));
  if (span.until !== undefined) query.set("until", String(Math.max(0, span.until)));
  if (edges.length) query.set("edges", edges.join(","));
  const said = String(query);
  return `/api/usage${said ? `?${said}` : ""}`;
}

export function usageEdges(filter, oldest, now = new Date()) {
  return edgesOf(filter.when, oldest, now);
}

export function chosenIn(filter) {
  return Boolean(filter.day) || KEYS.some((key) => filter[key]);
}
