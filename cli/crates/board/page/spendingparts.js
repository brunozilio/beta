import { open, state } from "./app.js";
import { h, icon } from "./dom.js";
import { figure, whenOf } from "./figures.js";
import { logo } from "./logos.js";
import { meter, nearLimit, shareOf } from "./setkit.js";
import { accountName, costOf, perTask, shownCost, squadName, tokensOf, windowOf } from "./spendingview.js";
import { NONE } from "./spendingquery.js";
import { t } from "./words.js";

const SHOWN = 5;

function stat(name, value) {
  return h("div.ug-stat", {}, h("span", {}, name), h("strong", {}, value));
}

export function stats(told) {
  return h("div.ug-stats", {}, stat(t("Estimated cost"), costOf(told) || "–"), stat(t("Tokens"), figure(told.tokens)), stat(t("Per task"), perTask(told)));
}

export function accounts(told, plans) {
  const rows = told.account.map((each) => {
    const most = windowOf(each.id, plans);
    const said = most ? [`${most.label}: ${shareOf(most.used)}%`, most.resets ? t("Resets {}", whenOf(most.resets)) : ""].filter(Boolean).join(" · ") : tokensOf(each);
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-tile", {}, each.id === NONE ? icon("code") : logo(each.id)), h("span.set-two", {}, h("strong", {}, accountName(each.id)), h(`small${most && nearLimit(most.used) ? ".hot" : ""}`, {}, said)), most ? meter(most.used, "i.set-meter.small") : null, h("span.ug-cost", {}, shownCost(each))));
  });
  return h("ul.set-list", {}, rows);
}

function share(sum, most) {
  const part = typeof sum.cost === "number" && most > 0 ? (sum.cost / most) * 100 : 0;
  return h("span.ug-share", { "aria-hidden": "true" }, h("b", { style: { width: `${part}%` } }));
}

function task(each, most) {
  const about = [each.key, squadName(each.squad)].filter(Boolean).join(" · ");
  const inner = [h("span.set-two", {}, h("strong", {}, each.title || t("Untitled")), about ? h("small", {}, about) : null), share(each, most), h("span.ug-cost", {}, shownCost(each))];
  const known = state.cards.some((card) => card.id === each.id);
  const line = known ? h("button.set-line.ug-go", { type: "button", "data-keep": `task:${each.id}`, onclick: () => open({ name: "card", id: each.id }) }, inner) : h("div.set-line", {}, inner);
  return h("li.set-item", {}, line);
}

function outside(sum, name, about) {
  if (!sum.calls) return null;
  return h("li.set-item.ug-apart", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, name), h("small", {}, about)), h("span.ug-cost", {}, shownCost(sum))));
}

export function tasks(told, whole, more) {
  const most = Math.max(...told.tasks.map((each) => each.cost || 0), 0);
  const shown = whole ? told.tasks : told.tasks.slice(0, SHOWN);
  const list = h("ul.set-list", {}, shown.map((each) => task(each, most)), outside(told.deleted, t("Deleted tasks"), t("Their sessions are kept, their names are not")), outside(told.apart, t("Outside a task"), t("The settings, the terminal and other sessions")));
  const rest = shown.length < told.tasks.length ? h("button.btn.ghost.ug-more", { type: "button", onclick: more }, t("Show more")) : null;
  return [list, rest];
}

export function unread(told) {
  return told.whole ? null : h("p.set-quiet.ug-unread", {}, t("The oldest usage was not read"));
}
