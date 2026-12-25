import { h } from "./dom.js";
import { figure } from "./figures.js";
import { costOf, perTask } from "./spendingview.js";
import { t } from "./words.js";

function stat(name, value) {
  return h("div.ug-stat", {}, h("span", {}, name), h("strong", {}, value));
}

export function stats(told) {
  return h("div.ug-stats", {}, stat(t("Estimated cost"), costOf(told) || "–"), stat(t("Tokens"), figure(told.tokens)), stat(t("Per task"), perTask(told)));
}

export function unread(told) {
  return told.whole ? null : h("p.set-quiet.ug-unread", {}, t("The oldest usage was not read"));
}
