import { h } from "./dom.js";
import { failingOf } from "./failing.js";
import { many, t } from "./words.js";

export const repeats = (card) => failingOf(card).times > 1;

export function failedLead(card) {
  const { times } = failingOf(card);
  return times > 1 ? many("Same error {} time", "Same error {} times", times) : t("Failed|state");
}

export function failActs(card, { retry, choose, investigate, stop = null, key = "↵", quiet = false }) {
  const again = repeats(card);
  const button = (look, label, run, letter) => h(`button.btn${look}`, { type: "button", onclick: run }, label, letter ? h("kbd", {}, letter) : null);
  const first = again || quiet ? "" : ".primary";
  return [
    again ? button("", t("Investigate in another task"), investigate) : null,
    again ? button(".primary", t("Choose another model"), choose) : null,
    button(first, t("Retry"), retry, quiet ? "" : key),
    again ? null : button(".ghost", t("Choose another model"), choose),
    again ? null : stop,
  ].filter(Boolean);
}
