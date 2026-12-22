import { h, replace } from "./dom.js";
import { keepFocus } from "./reviewstep.js";
import { countOf, progressOf } from "./stages.js";
import { stepRow } from "./stepper.js";
import { t } from "./words.js";

export function createProgress(onStep) {
  const count = h("span.tp-count");
  const list = h("ol.steps");
  const element = h("section.tp", { "aria-label": t("Progress"), tabindex: "-1", hidden: true }, h("div.changes-head", {}, h("h2.changes-label", {}, t("Progress")), count), list);
  let drawn = "";

  function paint(card) {
    const steps = progressOf(card);
    element.hidden = !steps.length;
    const whole = JSON.stringify(steps);
    if (whole === drawn) return;
    drawn = whole;
    count.textContent = countOf(steps);
    keepFocus(element, () => replace(list, steps.map((each, at) => stepRow({ ...each, key: `progress:${at}`, at: each.item }, onStep))));
  }

  return { element, paint };
}
