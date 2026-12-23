import { aboutOf, knownAct, wayName, whoName } from "./auditacts.js";
import { personOf } from "./avatar.js";
import { brand } from "./brand.js";
import { codeCard } from "./diffblock.js";
import { h } from "./dom.js";
import { detailsOf, whenOf } from "./figures.js";
import { roleName } from "./people.js";
import { language, t } from "./words.js";

const UNMAPPED = "unmapped.";
const SYSTEM = /^(?:server|daemon|agent|webhook|owner|watch .*)$/;

export const OUTCOMES = () => ({ done: t("Done"), refused: t("Refused"), failed: t("Failed") });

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
  return [
    links.task && known.card(links.task) ? { label: t("Open task"), view: { name: "card", id: links.task } } : null,
    links.project && known.squad(links.project) ? { label: t("Open squad"), view: { name: "projects", id: links.project } } : null,
    links.person && !SYSTEM.test(links.person) && known.manages() ? { label: t("Open person"), view: { name: "settings", id: "people" } } : null,
  ].filter(Boolean);
}

function objectOf(entry, known) {
  const summary = summaryOf(entry);
  const { task, ...rest } = summary;
  const found = task && known.card(task);
  if (knownAct(entry.did)) return [found ? found.key || found.title : "", ...aboutOf(entry, summary)].filter(Boolean).join(" · ");
  return [found ? found.key || found.title : "", detailsOf(found || !task ? rest : { ...rest, task })].filter(Boolean).join(" · ");
}

function cardOf(entry, known) {
  if (entry.links?.task) return known.card(entry.links.task);
  return known.worked?.(entry.links?.session || "", String(summaryOf(entry).workspace || ""));
}

function workedOn(entry, known) {
  const card = cardOf(entry, known);
  const about = [objectOf(entry, known), entry.links?.task || !card ? "" : card.key || card.title].filter(Boolean).join(" · ");
  const person = personOf({ id: entry.who, name: entry.name }, known.people?.());
  const whose = entry.who && entry.who !== "agent" ? t("Task of {}", whoName(person.id, person.name)) : "";
  return { about, whose };
}

export function actText(entry, known) {
  const { about, whose } = entry.agent ? workedOn(entry, known) : { about: objectOf(entry, known), whose: "" };
  const who = entry.own ? t("Server") : entry.agent ? brand.title : whoName(entry.who, entry.name);
  return [h("strong", {}, who), ` ${knownAct(entry.did) || entry.did || "—"}`, about ? [" ", h("b", {}, about)] : null, whose ? ` · ${whose}` : null];
}

export function outcomeMark(entry) {
  return entry.outcome === "done" || !entry.outcome ? null : h(`em.${entry.outcome}`, {}, OUTCOMES()[entry.outcome] || entry.outcome);
}

export function dayName(at, now = new Date()) {
  const day = new Date(at);
  const back = Math.round((new Date(now).setHours(12, 0, 0, 0) - new Date(day).setHours(12, 0, 0, 0)) / 86400000);
  if (back === 0) return t("Today");
  if (back === 1) return t("Yesterday");
  const year = day.getFullYear() === now.getFullYear() ? undefined : "numeric";
  const said = new Intl.DateTimeFormat(language(), { weekday: "long", day: "numeric", month: "long", year }).format(day);
  return said.charAt(0).toLocaleUpperCase(language()) + said.slice(1);
}

export function auditDetail(entry, known, open) {
  const raw = JSON.stringify(entry.record ?? {}, null, 2);
  const pair = ([name, value]) => (value ? h("div", {}, h("dt", {}, name), h("dd", {}, value)) : null);
  const main = [[t("Who"), whoName(entry.who, entry.name)], [t("Role"), entry.role ? roleName(entry.role) : ""], [t("Way in"), wayName(entry.via)], [t("Outcome"), OUTCOMES()[entry.outcome]], [t("When"), whenOf(entry.at)], [t("Action"), entry.did], [t("Kind"), entry.class ? titleOf(entry) : ""]];
  const links = linksOf(entry, known).map((each) => h("button.btn", { type: "button", onclick: () => open(each.view) }, each.label));
  return h(
    "div.au-detail",
    {},
    h("dl.au-main", {}, main.map(pair)),
    links.length ? h("div.set-doing", {}, links) : null,
    h("details", {}, h("summary", {}, t("Whole record")), h("dl.au-fields", {}, (entry.fields || []).flatMap(([key, value]) => [h("dt", {}, key), h("dd", {}, value)])), codeCard({ className: "au-raw", label: t("Raw record"), copy: raw, body: h("pre.au-json", { tabindex: "0" }, raw) })),
  );
}
