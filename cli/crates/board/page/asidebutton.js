import { h, icon, replace } from "./dom.js";
import { many, t } from "./words.js";

export function createAsideButton() {
  let toggle = () => {};
  const said = h("span.aside-said");
  const button = h("button.drop.aside-pick", { type: "button", hidden: true, "data-side": "top", "data-side-toggle": "", onclick: () => toggle() }, icon("sidebar", "flipped"), said);

  function paint(panel) {
    button.hidden = !panel;
    if (!panel) return;
    toggle = panel.toggle;
    const { figures, on } = panel;
    const label = on ? t("Hide panel") : t("Show panel");
    const files = figures ? many("{} file", "{} files", figures.files) : "";
    replace(said, figures ? [h("span.aside-files", {}, files), h("span.d-add", {}, `+${figures.added}`), h("span.d-del", {}, `−${figures.removed}`)] : null);
    button.classList.toggle("on", on);
    button.dataset.tip = label;
    button.setAttribute("aria-expanded", String(on));
    button.setAttribute("aria-label", figures ? `${label}: ${files} +${figures.added} −${figures.removed}` : label);
  }

  return { button, paint };
}
