import { h, icon, replace } from "./dom.js";
import { t } from "./words.js";

const BOARD = { name: "board" };

export function trail(view, { workspace, key = "", title, waiting = 0, squad = "" }) {
  const home = { label: workspace, still: true };
  if (view.name === "card") return [{ label: t("Board"), view: BOARD }, { label: title || key, key: title ? key : "" }];
  if (view.name === "inbox") return [{ label: t("Inbox"), count: waiting }];
  if (view.name === "projects") return squad ? [{ label: t("Squads") }, { label: squad, still: true }] : [{ label: t("Squads") }];
  if (view.name === "settings") return [{ label: t("Settings") }];
  return [home, { label: t("Board") }];
}

export function createTop(go, { lead = [], end = [] } = {}) {
  const crumbs = h("nav.crumbs", { "aria-label": t("Breadcrumb") });
  const tools = h("div.top-tools");
  const element = h("header.top", {}, crumbs, lead, tools, end);

  function update(steps) {
    const last = steps.length - 1;
    replace(
      crumbs,
      steps.map((step, at) => [
        at ? h("span.crumb-sep", { "aria-hidden": "true" }, icon("right")) : null,
        step.key ? h("span.crumb-key", {}, step.key) : null,
        step.still ? h("span.crumb.still", {}, step.label) : at === last || !step.view ? h("span.crumb-title", { "aria-current": at === last ? "page" : null, title: step.label }, step.label) : h("button.crumb", { onclick: () => go(step.view) }, step.label),
        step.count ? h("b.count", {}, step.count) : null,
      ]),
    );
  }

  return { element, tools, update };
}
