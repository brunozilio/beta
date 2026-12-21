import { codeCard } from "./diffblock.js";
import { h } from "./dom.js";
import { detailsOf, whenOf } from "./figures.js";
import { t } from "./words.js";

const UNMAPPED = "unmapped.";

export const CHOSEN = ["who", "did", "via", "outcome"];
export const PERIODS = () => [
  { id: "today", name: t("Today"), days: 1 },
  { id: "7", name: t("Last 7 days"), days: 7 },
  { id: "30", name: t("Last 30 days"), days: 30 },
];

function midnight(day, shift = 0) {
  const at = new Date(day);
  at.setHours(0, 0, 0, 0);
  at.setDate(at.getDate() + shift);
  return at.getTime();
}

function dayOf(text) {
  const [year, month, day] = String(text || "").split("-").map(Number);
  return year && month && day ? new Date(year, month - 1, day) : null;
}

export function periodOf(period, now = new Date()) {
  if (!period) return {};
  if (period.id === "range") {
    const from = dayOf(period.from);
    const to = dayOf(period.to);
    return { since: from ? midnight(from) : undefined, until: to ? midnight(to, 1) : undefined };
  }
  const days = PERIODS().find((each) => each.id === period.id)?.days;
  return days ? { since: midnight(now, 1 - days) } : {};
}

export function auditPath(filter, before, now = new Date()) {
  const query = new URLSearchParams({ q: filter.words || "" });
  for (const key of CHOSEN) if (filter[key]) query.set(key, filter[key]);
  const { since, until } = periodOf(filter.period, now);
  if (since !== undefined) query.set("since", String(since));
  if (until !== undefined) query.set("until", String(until));
  if (before) query.set("before", before);
  return `/api/audit?${query}`;
}

export function paging(rows, next) {
  return { more: next !== null, none: rows === 0 && next === null };
}

export function narrowed(filter) {
  return Boolean(filter.words?.trim() || filter.period || CHOSEN.some((key) => filter[key]));
}

function periodName(period) {
  if (period.id !== "range") return PERIODS().find((each) => each.id === period.id)?.name || "";
  return [period.from, period.to].filter(Boolean).join(" – ");
}

export function chipValue(key, filter, facets) {
  const chosen = filter[key];
  if (!chosen) return "";
  if (key === "who") return facets.people.find((each) => each.id === chosen)?.name || chosen;
  if (key === "outcome") return OUTCOMES().find((each) => each.id === chosen)?.name || chosen;
  if (key === "period") return periodName(chosen);
  return chosen;
}

export const OUTCOMES = () => [
  { id: "done", name: t("Done") },
  { id: "refused", name: t("Refused") },
  { id: "failed", name: t("Failed") },
];

export function summaryOf(entry) {
  if (!entry.class) return entry.record || {};
  const fields = Object.fromEntries(entry.fields);
  const shown = {};
  for (const [key, value] of entry.fields) if (key.startsWith(UNMAPPED)) shown[key.slice(UNMAPPED.length)] = value;
  const entity = fields["entity.name"] || fields["entity.uid"];
  if (fields["entity.type"] && entity !== entry.did) shown[fields["entity.type"]] = entity;
  if (entry.links?.task) shown.task = entry.links.task;
  return shown;
}

export function titleOf(entry) {
  return entry.class ? `${entry.class} · ${entry.activity}` : entry.did;
}

export function linksOf(entry, known) {
  const links = entry.links || {};
  const go = (view) => () => known.open(view);
  return [
    links.task && known.task(links.task) ? { label: t("Open task"), run: go({ name: "card", id: links.task }) } : null,
    links.project && known.squad(links.project) ? { label: t("Open squad"), run: go({ name: "projects", id: links.project }) } : null,
    links.person && known.manages ? { label: t("Open person"), run: go({ name: "settings", id: "users" }) } : null,
  ].filter(Boolean);
}

function outcomeOf(entry) {
  if (entry.outcome === "done") return null;
  const named = OUTCOMES().find((each) => each.id === entry.outcome);
  return h(`span.au-outcome.${entry.outcome}`, {}, named?.name || entry.outcome);
}

export function auditRow(entry, toggle) {
  const at = entry.at ? new Date(entry.at) : null;
  return h(
    "tr.au-row",
    { tabindex: "-1", "aria-expanded": "false", onclick: toggle },
    h("td.au-when", {}, at ? h("time", { datetime: at.toISOString() }, whenOf(entry.at)) : "—"),
    h("td.au-who", { title: entry.via || null }, entry.name || entry.who || "—"),
    h("td.au-did", {}, h("span.au-act", {}, entry.did || "—"), outcomeOf(entry)),
    h("td.au-about", {}, detailsOf(summaryOf(entry))),
  );
}

export function auditDetail(entry, known) {
  const raw = JSON.stringify(entry.record ?? {}, null, 2);
  const links = linksOf(entry, known).map((link) => h("button.btn.au-link", { type: "button", onclick: link.run }, link.label));
  return h(
    "div.au-detail",
    {},
    h("div.au-detail-head", {}, h("h3.au-title", {}, titleOf(entry)), links.length ? h("div.au-links", {}, links) : null),
    h(
      "dl.au-fields",
      {},
      (entry.fields || []).flatMap(([key, value]) => [h("dt", {}, key), h("dd", {}, value)]),
    ),
    codeCard({ className: "au-raw", label: t("Raw record"), copy: raw, body: h("pre.au-json", { tabindex: "0" }, raw) }),
  );
}
