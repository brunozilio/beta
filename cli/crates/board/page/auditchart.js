import { spanName } from "./auditquery.js";
import { h, replace } from "./dom.js";
import { countOf } from "./figures.js";
import { stepOf } from "./setkit.js";
import { many, t } from "./words.js";

export function barName(edges, at, [all, other]) {
  const said = many("{} action", "{} actions", all).replace(String(all), countOf(all));
  return [`${spanName(edges, at)}: ${said}`, other ? t("{} not done", countOf(other)) : ""].filter(Boolean).join(", ");
}

export function auditChart(pick) {
  const element = h("div.au-chart", { role: "group", "aria-label": t("Actions over time"), onkeydown: steer });
  let from = -1;

  function steer(event) {
    const all = [...element.children];
    const next = stepOf(event.key, all.indexOf(event.target), all.length);
    if (next < 0) return;
    event.preventDefault();
    stop(all, next);
    all[next].focus();
  }

  function stop(all, at) {
    from = at;
    all.forEach((each, index) => (each.tabIndex = index === at ? 0 : -1));
  }

  function show(edges, bars, chosen) {
    element.hidden = bars.length < 2;
    if (element.hidden) return replace(element);
    const top = Math.max(...bars.map(([all]) => all), 1);
    const held = element.contains(document.activeElement);
    const look = (at) => (chosen < 0 ? "" : at === chosen ? ".on" : ".off");
    replace(
      element,
      bars.map((bar, at) => {
        const name = barName(edges, at, bar);
        return h(`button${look(at)}`, { type: "button", "aria-pressed": String(at === chosen), "aria-label": name, "data-tip": name, "data-side": "top", onclick: () => ((from = at), pick(at === chosen ? -1 : at)) }, bar[0] ? h("i", { style: { height: `${(bar[0] / top) * 100}%` } }) : null);
      }),
    );
    const all = [...element.children];
    stop(all, chosen >= 0 ? chosen : from >= 0 && from < all.length ? from : all.length - 1);
    if (held) all[from].focus({ preventScroll: true });
  }

  return { element, show };
}
