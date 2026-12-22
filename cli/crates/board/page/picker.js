import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { OFF, TIERS, chosenFor, openGrid, saidOf, wholeName } from "./modelgrid.js";
import { effortLabel, modelLabel } from "./models.js";
import { t } from "./words.js";

const SIDE = "top-end";

export function createPicker({ now, choose, usual = () => null, stands = () => null, leads = () => "main" }) {
  const button = h("button.drop.pick", { type: "button", "aria-haspopup": "dialog", "data-side": "top", onclick: () => toggle() });

  function paint() {
    const { model, effort } = now();
    const others = TIERS.map((tier) => ({ tier, ...chosenFor(now(), tier) })).filter((each) => each.own);
    const told = others.map((each) => `${wholeName(each.tier)}: ${saidOf(each)}`);
    replace(
      button,
      model ? h("span.pick-logo", {}, logo(brandOf(model))) : null,
      h("span.pick-model", {}, modelLabel(model)),
      h("span.pick-effort", {}, effortLabel(effort)),
      others.length ? h("span.pick-others", {}, others.map((each) => h("i", {}, each.model === OFF ? icon("person") : logo(brandOf(each.model || model))))) : null,
      h("span.glyph", {}, icon("down")),
    );
    if (told.length) button.dataset.tip = told.join(" · ");
    else delete button.dataset.tip;
    button.setAttribute("aria-label", t("Model and effort: {}", [saidOf({ model, effort }), ...told].join(" · ")));
  }

  const grid = (listing) => openGrid({ anchor: stands() || button, side: SIDE, now, choose, usual: usual(), listing });

  function toggle() {
    if (button.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor: button });
    grid("");
  }

  return { button, paint, open: (view) => grid(view === "model" ? leads() : "") };
}
