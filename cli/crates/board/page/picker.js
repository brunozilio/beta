import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { OFF, TIERS, chosenFor, openModels, saidOf, wholeName } from "./modelgrid.js";
import { effortLabel, modelLabel } from "./models.js";
import { t } from "./words.js";

const SIDE = "top-end";

export function createPicker({ now, choose, stands = () => null, leads = () => "main" }) {
  const button = h("button.drop.pick", { type: "button", "aria-haspopup": "dialog", "data-side": "top", onclick: () => toggle() });

  function paint() {
    const { model, effort } = now();
    const others = TIERS.map((tier) => ({ tier, ...chosenFor(now(), tier) })).filter((each) => each.own);
    const told = others.map((each) => `${wholeName(each.tier)}: ${saidOf(each)}`);
    replace(
      button,
      model ? h("span.pick-logo", {}, logo(brandOf(model))) : null,
      h("span.pick-model", {}, modelLabel(model)),
      model ? h("span.pick-effort", {}, effortLabel(effort)) : null,
      others.length ? h("span.pick-others", {}, others.map((each) => h("i", {}, each.model === OFF ? icon("person") : logo(brandOf(each.model || model))))) : null,
      h("span.glyph", {}, icon("down")),
    );
    if (told.length) button.dataset.tip = told.join(" · ");
    else delete button.dataset.tip;
    button.setAttribute("aria-label", t("Model and effort: {}", [saidOf({ model, effort }), ...told].join(" · ")));
  }

  const grid = (stage, left) => openModels({ left, anchor: stands() || button, side: SIDE, now, choose, stage });

  function toggle() {
    if (button.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor: button });
    grid("");
  }

  return { button, paint, open: (_view, left) => grid(leads() === "main" ? "" : "build", left) };
}
