import { PERIODS, rangeOf } from "./auditquery.js";
import { h, icon } from "./dom.js";
import { openMenu } from "./menu.js";
import { t } from "./words.js";

export function chip(key, name, shown, ask, clear) {
  const pick = h("button.au-pick", { type: "button", "aria-haspopup": ask ? "dialog" : null, "aria-expanded": ask ? "false" : null, "aria-label": shown ? `${name}: ${shown}` : name, "data-keep": key, onclick: (event) => (ask ? ask(event.currentTarget) : clear()) }, h("span", {}, shown || name), clear ? null : icon("down"));
  const drop = clear ? h("button.au-drop", { type: "button", "aria-label": `${t("Clear")}: ${name}`, onclick: clear }, icon("x")) : null;
  return h(`span.au-chip${clear ? ".on" : ""}`, {}, pick, drop);
}

function dates(anchor, when, choose) {
  const range = rangeOf(when) || { from: "", to: "" };
  const change = () => (from.value || to.value) && choose({ when: `${from.value}_${to.value}` });
  const input = (name, value) => h("input.au-date", { type: "date", value, "aria-label": name, onchange: change });
  const [from, to] = [input(t("From"), range.from), input(t("To"), range.to)];
  const kept = (event) => event.key !== "Escape" && event.stopPropagation();
  const head = h("div.au-range", { onkeydown: kept }, h("label", {}, t("From"), from), h("label", {}, t("To"), to));
  openMenu({ anchor, label: t("Between dates"), groups: [], head, width: 300, side: "bottom-end", className: "pick" });
  from.focus();
}

export function periodMenu(chips, anchor, { when, choose, side = () => "", ...menu }) {
  const items = PERIODS().map((each) => ({ label: each.name, side: side(each.id), on: when === each.id, run: () => choose({ when: each.id }) }));
  const between = { label: t("Between dates"), on: Boolean(rangeOf(when)), run: () => dates(chips.querySelector('[data-keep="when"]'), when, choose) };
  openMenu({ ...menu, anchor, label: t("Period"), groups: [{ items: [...items, between] }], side: "bottom-end" });
}
