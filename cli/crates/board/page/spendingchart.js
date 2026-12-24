import { spanName } from "./auditquery.js";
import { h, replace } from "./dom.js";
import { figure } from "./figures.js";
import { stepOf } from "./setkit.js";
import { REST, topOf } from "./spendingview.js";
import { language, money, t } from "./words.js";

const EDGE = 0.25;

function short(amount) {
  return new Intl.NumberFormat(language(), { style: "currency", currency: "USD", minimumFractionDigits: 0, maximumFractionDigits: amount < 1 ? 2 : 1 }).format(amount);
}

export const COST = { name: () => t("Estimated cost over time"), said: money, short, top: topOf };
const TOKENS = { name: () => t("Tokens over time"), said: (amount) => t("{} tokens", figure(amount)), short: figure, top: topOf };

const totalOf = (bar) => (bar.length && bar.every((each) => each === null) ? null : bar.reduce((sum, each) => sum + each, 0));

export function usageChart(pick) {
  const element = h("div.ug-chart");
  const tip = h("div.ug-tip", { hidden: true, "aria-hidden": "true" });
  let from = -1;

  function hide() {
    tip.hidden = true;
    element.querySelector(".at")?.classList.remove("at");
  }

  function show(edges, { priced, parts, bars }, { chosen, nameOf, kind: own }) {
    const held = element.contains(document.activeElement);
    const kind = own || (priced ? COST : TOKENS);
    const said = (amount) => (amount === null ? "–" : kind.said(amount));
    const named = (part) => (part.id === REST ? t("Other") : nameOf(part.id));
    const totals = bars.map(totalOf);
    const top = kind.top(Math.max(...totals));
    const all = bars.map((bar, at) => {
      const whole = `${spanName(edges, at)}: ${said(totals[at])}`;
      const each = parts.map((part, index) => (bar[index] ? `${named(part)} ${said(bar[index])}` : "")).filter(Boolean);
      const stack = parts.map((part, index) => (bar[index] ? h(`i.${part.look}`, { style: { height: `${(bar[index] / top) * 100}%` } }) : null)).reverse();
      const over = () => point(at);
      return h(`button${chosen >= 0 && chosen !== at ? ".off" : ""}`, { type: "button", "aria-pressed": String(at === chosen), "aria-label": [whole, ...each].join(", "), onpointerenter: over, onfocus: over, onblur: hide, onclick: () => ((from = at), pick(at === chosen ? -1 : at)) }, h("span", {}, stack));
    });

    function point(at) {
      hide();
      all[at].classList.add("at");
      const rows = parts.map((part, index) => (bars[at][index] ? h("span", {}, h(`i.ug-key.${part.look}`), h("span", {}, named(part)), h("b", {}, said(bars[at][index]))) : null));
      replace(tip, h("strong", {}, spanName(edges, at), h("b", {}, said(totals[at]))), parts.length > 1 ? rows : null);
      const place = (at + 0.5) / all.length;
      tip.style.left = `${place * 100}%`;
      tip.style.transform = `translateX(${place < EDGE ? "0" : place > 1 - EDGE ? "-100%" : "-50%"})`;
      tip.hidden = false;
    }

    function stop(at) {
      from = at;
      all.forEach((each, index) => (each.tabIndex = index === at ? 0 : -1));
    }

    function steer(event) {
      const next = stepOf(event.key, all.indexOf(event.target), all.length);
      if (next < 0) return;
      event.preventDefault();
      stop(next);
      all[next].focus();
    }

    hide();
    const plot = h("div.ug-plot", { role: "group", "aria-label": kind.name(), onkeydown: steer, onpointerleave: hide }, all);
    const scale = [top, top / 2, 0].map((amount) => h("span", {}, h("small", {}, kind.short(amount))));
    replace(
      element,
      own && parts.length < 2 ? null : h("div.ug-legend", {}, parts.map((part) => h("span", {}, h(`i.ug-key.${part.look}`), named(part)))),
      h("div.ug-frame", {}, h("div.ug-scale", { "aria-hidden": "true" }, scale), plot, tip),
      h("div.ug-ends", { "aria-hidden": "true" }, h("span", {}, spanName(edges, 0)), h("span", {}, spanName(edges, all.length - 1))),
    );
    stop(chosen >= 0 ? chosen : from >= 0 && from < all.length ? from : all.length - 1);
    if (held) all[from].focus({ preventScroll: true });
  }

  return { element, show };
}
