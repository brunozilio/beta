import { sectionHead } from "./connect.js";
import { h, icon } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { openMenu } from "./menu.js";
import { MODELS_WIDTH, SEARCHED, modelGroups } from "./modelmenu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows } from "./models.js";
import { t } from "./words.js";

const TITLES = {
  main: { name: () => t("Main model"), about: () => "" },
  small: { name: () => t("Small model"), about: () => t("titles, recaps, suggestions and the explore agent") },
  execute: { name: () => t("Execute model"), about: () => t("the agents that ask for the execute model") },
};

export function titled(role) {
  if (Object.hasOwn(TITLES, role.name)) return { name: TITLES[role.name].name(), about: TITLES[role.name].about() };
  const name = t("{} model", role.name);
  return { name: name[0].toUpperCase() + name.slice(1), about: role.about || "" };
}

export function roleLine(role, field, value) {
  const named = role.name === "main" ? "/model" : `/model ${role.name}`;
  return field === "effort" ? `${named} effort ${value}` : `${named} ${value || "off"}`;
}

export function offeredTo(role, main, models) {
  if (role.name === "main") return { chosen: role.model, rows: modelRows(models, "", role.model) };
  const brand = brandOf(main);
  const own = (id) => Boolean(brand) && brandOf(id) === brand;
  const chosen = own(role.model) ? role.model : "";
  return { chosen, rows: [{ value: "", title: t("Provider default"), on: !chosen }, ...modelRows(models.filter(own), "", chosen)] };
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
  const { name, about } = titled(role);
  const { chosen, rows: offered } = offeredTo(role, main, models);
  const pick = (field, value) => value !== (field === "model" ? chosen : role[field]) && rows.choose(role, field, value, roleLine(role, field, value));
  const effort = role.effort
    ? picker({
        keep: `role:${role.name}:effort`,
        label: `${name}, ${t("Effort")}`,
        shown: effortLabel(role.effort),
        groups: [{ items: EFFORTS.map((each) => ({ label: each.label(), on: each.value === role.effort, run: () => pick("effort", each.value) })) }],
        running: rows.running,
      })
    : null;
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
      h("span.set-tile", {}, main ? logo(brandOf(main)) : icon("code")),
      h("span.set-two", {}, h("span.set-name", {}, name), about ? h("span.set-sub", { title: about }, about) : null),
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
