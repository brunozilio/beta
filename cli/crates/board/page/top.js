import { h, icon, replace } from "./dom.js";
import { t } from "./words.js";

const BOARD = { name: "board" };

export function trail(view, { workspace, key = "", title, waiting = 0, squad = "" }) {
  const home = { label: workspace, view: BOARD };
  const task = [key, title].filter(Boolean).join(" ");
  if (view.name === "card" && view.look === "review") return [{ label: t("Board"), view: BOARD }, { label: task, view: { name: "card", id: view.id } }, { label: t("Review") }];
  if (view.name === "card") return [{ label: t("Board"), view: BOARD }, { label: task }];
  if (view.name === "inbox") return [{ label: t("Inbox"), count: waiting }];
  if (view.name === "projects") return squad ? [{ label: t("Squads") }, { label: squad }] : [{ label: t("Squads") }];
  if (view.name === "settings") return [home, { label: t("Settings") }];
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
        at === last || !step.view ? h("span.crumb-title", { "aria-current": at === last ? "page" : null, title: step.label }, step.label) : h("button.crumb", { onclick: () => go(step.view) }, step.label),
        step.count ? h("b.count", {}, step.count) : null,
      ]),
    );
  }

  return { element, tools, update };
}
