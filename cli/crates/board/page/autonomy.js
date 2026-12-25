import { h, replace } from "./dom.js";
import { repaint, scope } from "./setkit.js";
import { t } from "./words.js";

const LEVELS = () => [
  { id: "merge", name: t("Fix and merge"), note: t("A low risk goes in without a review") },
  { id: "fix", name: t("Only fix"), note: t("A person does every merge") },
  { id: "off", name: t("Off"), note: t("Findings, conflicts, checks and merges wait for you") },
];

export function autonomyField({ now, change }) {
  const element = h("div.sq-alone");
  const choose = (id) => {
    change(id);
    draw();
  };
  const draw = () =>
    repaint(element, () => {
      const options = LEVELS();
      const chosen = options.find((each) => each.id === now());
      replace(element, scope({ label: t("Automatic review"), options, on: now(), choose }), h("p.sq-used", { role: "status" }, chosen?.note || ""));
    });
  draw();
  return element;
}
