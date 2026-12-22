import { h, icon, replace } from "./dom.js";
import { api, attempt, card as cardOf, render, state } from "./app.js";
import { brandOf, logo } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { TIERS, chosenFor, levelLabel, openGrid, saidOf, tierName } from "./modelgrid.js";
import { modelLabel } from "./models.js";
import { t } from "./words.js";

const made = new Map();

export function choicesOf(card) {
  return { models: state.models, model: card?.model || state.model, effort: card?.effort || state.effort, tiers: card?.tiers || {}, shared: state.tiers };
}

function create(id) {
  const now = () => choicesOf(cardOf(id));
  const title = h("h3.tm-title");
  const rows = ["main", ...TIERS].map((tier) => ({ tier, button: h("button.tm-row", { type: "button", "data-whole": ".tm-model", "data-side": "top", "aria-haspopup": "dialog", "aria-expanded": "false" }) }));

  function choose(fields) {
    const card = cardOf(id);
    if (!card) return;
    Object.assign(card, fields);
    attempt(() => api("PATCH", `/api/cards/${id}`, fields));
    render();
  }

  for (const { tier, button } of rows) {
    button.addEventListener("click", () => {
      if (button.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor: button });
      openGrid({ anchor: button, side: "auto-end", now, choose, tier });
    });
  }

  const element = h("section.tm", {}, title, rows.map((row) => row.button));
  const foot = h("div", {}, element);

  function paint(rest) {
    title.textContent = t("Models");
    element.setAttribute("aria-label", t("Models"));
    for (const { tier, button } of rows) {
      const chosen = chosenFor(now(), tier);
      button.disabled = !state.may.drive;
      button.classList.toggle("own", chosen.own);
      button.setAttribute("aria-label", `${tierName(tier)}: ${saidOf(chosen)}`);
      replace(button, h("span", {}, tierName(tier)), h("span.tm-value", {}, logo(brandOf(chosen.model || now().model)), h("span.tm-model", {}, modelLabel(chosen.model)), h("span.tm-level", {}, levelLabel(chosen.effort)), state.may.drive ? icon("down") : null));
    }
    for (const old of [...foot.children].slice(1)) old.remove();
    if (rest) foot.append(rest);
    return foot;
  }

  return { paint };
}

export function taskFoot(card, rest) {
  if (!card.worktree && !rest) return null;
  if (!made.has(card.id)) made.set(card.id, create(card.id));
  return made.get(card.id).paint(rest);
}
