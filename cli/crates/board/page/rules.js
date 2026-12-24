import { h, replace } from "./dom.js";
import { api, attempt, mayOn, state, toast } from "./app.js";
import { offerLine, offerOf } from "./trust.js";
import { language, t } from "./words.js";

function day(moment) {
  return new Intl.DateTimeFormat(language(), { day: "numeric", month: "short", year: "numeric" }).format(new Date(moment));
}

export function offerFor(ask, card, { busy = "", choose }) {
  const squad = state.projects.find((project) => project.id === card.project)?.name || "";
  return offerLine(offerOf(ask, state.me.id, mayOn(card)), { squad, whole: state.may.manage, busy, choose });
}

export function rulesField(project = "") {
  const element = h("div.rules", { hidden: true });
  let rules = [];

  async function remove(rule) {
    const left = await attempt(() => api("DELETE", "/api/rules", { project: rule.project, rule: rule.id }));
    if (!left) return load();
    toast(t("Rule removed"));
    show(left);
  }

  function row(rule) {
    const name = state.people.find((each) => each.id === rule.by.id)?.name || rule.by.name;
    const reach = !rule.active ? t("No longer applies") : rule.whole ? "" : t("Own tasks only");
    const about = [project ? "" : rule.squad, t("{} since {}", name, day(rule.at)), reach].filter(Boolean).join(" · ");
    return h("li", {}, h("div", {}, h("code", {}, rule.action), h("small", {}, about)), h("button.btn.ghost", { type: "button", "aria-label": t("Remove {}", rule.action), onclick: () => remove(rule) }, t("Remove")));
  }

  function show(told) {
    rules = told.rules.filter((rule) => !project || rule.project === project);
    element.hidden = !rules.length;
    replace(element, h("span.rules-name", {}, t("Always accepted")), h("ul", {}, rules.map(row)));
  }

  async function load() {
    const told = await attempt(() => api("GET", "/api/rules"));
    if (told) show(told);
  }

  load();
  return element;
}
