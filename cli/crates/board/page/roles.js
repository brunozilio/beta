import { sectionHead } from "./connect.js";
import { h, icon } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { openMenu } from "./menu.js";
import { MODELS_WIDTH, SEARCHED, modelGroups } from "./modelmenu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows } from "./models.js";
import { t } from "./words.js";

const TITLES = {
  main: () => t("Main model"),
  small: () => t("Small model"),
  execute: () => t("Execute model"),
};

export function titled(role) {
  if (Object.hasOwn(TITLES, role.name)) return TITLES[role.name]();
  const name = t("{} model", role.name);
  return name[0].toUpperCase() + name.slice(1);
}

export function roleLine(role, field, value) {
  const named = role.name === "main" ? "/model" : `/model ${role.name}`;
  return field === "effort" ? `${named} effort ${value || "off"}` : `${named} ${value || "off"}`;
}

export function offeredTo(role, models) {
  const rows = modelRows(models, "", role.model);
  return role.name === "main" ? rows : [{ value: "", title: t("Provider default"), on: !role.model }, ...rows];
}

export function effortsFor(role) {
  const levels = EFFORTS.map((each) => ({ value: each.value, label: each.label(), on: each.value === role.effort }));
  const fixed = role.name === "main" || role.name === "small";
  return fixed ? levels : [{ value: "", label: t("Agent's effort"), on: !role.effort }, ...levels];
}

function picker({ keep, label, shown, groups, running, wide }) {
  const open = (event) => {
    if (running) return;
    const many = groups.flatMap((group) => group.items).length > SEARCHED;
    openMenu({ anchor: event.currentTarget, label, search: many, placeholder: t("Search…"), side: "auto-end", width: wide ? MODELS_WIDTH : 0, groups });
  };
  return h(
    `button.select.set-pick${wide ? ".wide" : ""}`,
    { type: "button", "aria-haspopup": "listbox", "aria-expanded": "false", "aria-disabled": running ? "true" : null, "aria-label": `${label}: ${shown}`, "data-keep": keep, onclick: open },
    shown,
  );
}

function roleRow(role, main, models, rows) {
  const name = titled(role);
  const chosen = role.model;
  const offered = offeredTo(role, models);
  const pick = (field, value) => value !== role[field] && rows.choose(role, field, value, roleLine(role, field, value));
  const effort = picker({
    keep: `role:${role.name}:effort`,
    label: `${name}, ${t("Effort")}`,
    shown: role.effort ? effortLabel(role.effort) : t("Agent's effort"),
    groups: [{ items: effortsFor(role).map(({ value, label, on }) => ({ label, on, run: () => pick("effort", value) })) }],
    running: rows.running,
  });
  const standard = offered.filter((each) => !each.value).map((each) => ({ label: each.title, on: each.on, run: () => pick("model", "") }));
  const model = picker({
    keep: `role:${role.name}:model`,
    label: name,
    shown: chosen || role.name === "main" ? modelLabel(chosen) : t("Provider default"),
    groups: [...(standard.length ? [{ items: standard }] : []), ...modelGroups(offered.filter((each) => each.value), (value) => pick("model", value))],
    running: rows.running,
    wide: true,
  });
  return h(
    "li.set-item",
    { "aria-label": name },
    h(
      "div.set-line.set-role",
      {},
      h("span.set-tile", {}, chosen || main ? logo(brandOf(chosen || main)) : icon("code")),
      h("span.set-two", {}, h("span.set-name", {}, name)),
      h("span.set-picks", {}, effort, model),
    ),
  );
}

export function rolesSection(found, rows) {
  const roles = found.roles || [];
  const main = roles.find((role) => role.name === "main")?.model || "";
  return h(
    "section.set-section",
    {},
    sectionHead(t("Models"), ""),
    h("ul.set-list", {}, roles.map((role) => roleRow(role, main, found.models || [], rows))),
  );
}
