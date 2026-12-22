import { h, icon, replace } from "./dom.js";
import { api, attempt, card as cardOf, render, state } from "./app.js";
import { brandOf, logo } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { TIERS, chosenFor, levelLabel, openGrid, saidOf, tierName } from "./modelgrid.js";
import { modelLabel } from "./models.js";
import { t } from "./words.js";

export const ROLES = ["main", ...TIERS];

export function choicesOf(card) {
  return { models: state.models, model: card?.model || state.model, effort: card?.effort || state.effort, tiers: card?.tiers || {}, shared: state.tiers };
}

export function chooseModels(id, fields) {
  const card = cardOf(id);
  if (!card) return;
  Object.assign(card, fields);
  render();
  attempt(() => api("PATCH", `/api/cards/${id}`, fields));
}

export function createTaskModels(id) {
  const now = () => choicesOf(cardOf(id));
  const rows = ROLES.map((tier) => ({ tier, button: h("button.tm-row", { type: "button", "data-whole": ".tm-model", "data-side": "top", "aria-haspopup": "dialog", "aria-expanded": "false" }) }));
  for (const { tier, button } of rows) {
    button.addEventListener("click", () => {
      if (button.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor: button });
      openGrid({ anchor: button, side: "auto-end", now, choose: (fields) => chooseModels(id, fields), tier });
    });
  }
  const element = h("section.tm", { "aria-label": t("Models") }, h("h2.changes-label", {}, t("Models")), rows.map((row) => row.button));

  function paint() {
    for (const { tier, button } of rows) {
      const chosen = chosenFor(now(), tier);
      button.disabled = !state.may.drive;
      button.classList.toggle("own", chosen.own);
      button.setAttribute("aria-label", `${tierName(tier)}: ${saidOf(chosen)}`);
      replace(button, h("span", {}, tierName(tier)), h("span.tm-value", {}, logo(brandOf(chosen.model || now().model)), h("span.tm-model", {}, modelLabel(chosen.model)), h("span.tm-level", {}, levelLabel(chosen.effort)), state.may.drive ? icon("down") : null));
    }
  }

  return { element, paint };
}
