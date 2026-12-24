import { api, open, state } from "./app.js";
import { dateOf, edgesOf, measured, periodName, sliceOf, spanName } from "./auditquery.js";
import { squadBadge } from "./avatar.js";
import { attention, flow, kindOf, rowOf, squads, tiles } from "./dashparts.js";
import { beforeOf, costPath, dashHash, monthOf, readDash, spanOf } from "./dashquery.js";
import { attentionOf, changeOf, deliveriesOf, flowOf, inSquad, METRICS, seriesOf, squadName, squadsOf, valuesOf } from "./dashview.js";
import { h, replace } from "./dom.js";
import { chip, periodMenu } from "./filterchips.js";
import { openMenu } from "./menu.js";
import { repaint, waitingLines } from "./setkit.js";
import { usageChart } from "./spendingchart.js";
import { NONE } from "./spendingquery.js";
import { t } from "./words.js";

const FRESH = 30_000;
const ROUNDS = 20;
const BLANK = { told: null, earlier: null, month: null };

function onChange(draw) {
  let drawn = "";
  return (told) => {
    const wanted = JSON.stringify(told);
    if (wanted === drawn) return;
    drawn = wanted;
    draw(told);
  };
}

const painter = (element, draw) => onChange((told) => repaint(element, () => replace(element, draw(told))));

export function mountDashboard(root) {
  let filter = readDash(location.hash);
  let costs = BLANK;
  let bars = { of: "", all: null };
  let edges = [];
  let oldest = Infinity;
  let failed = "";
  let whole = false;
  let asking = 0;

  const chips = h("div.au-chips", { role: "group", "aria-label": t("Filters") });
  const [moving, waiting, figures, teams] = ["div", "div", "div", "div"].map((tag) => h(tag));
  const chart = usageChart((at) => choose({ day: at < 0 ? "" : dateOf(edges[at]) }));
  const part = (name, ...inside) => h("section", { "aria-label": name }, h("h2.ug-name", {}, name), inside);
  const body = h("div.dash-body", {}, waitingLines(6));
  root.append(h("section.dash", { "aria-label": t("Dashboard") }, h("div.dash-in", {}, chips, body)));

  const paintFlow = painter(moving, flow);
  const paintWaiting = painter(waiting, (told) => attention(told, { go: (id) => open({ name: "card", id }), more: () => ((whole = true), paint()) }));
  const paintTiles = painter(figures, (told) => tiles(told, { pick: (show) => choose({ show }), again: load }));
  const paintSquads = painter(teams, (told) => squads(told, (squad) => choose({ squad })));
  const paintChart = onChange(({ show, series, chosen }) => chart.show(edges, { parts: [{ id: show, look: "hue-0" }], bars: series.map((each) => [each]) }, { chosen, nameOf: () => kindOf(show).name(), kind: kindOf(show) }));

  const barsKey = () => `${filter.squad}\n${edges}`;

  function edgesNow(now) {
    const first = deliveriesOf(inSquad(state.cards, filter.squad)).map((each) => each.at);
    const from = measured(filter.when) ? Math.min(oldest, ...first) : now;
    return edgesOf(filter.when, Number.isFinite(from) ? from : null, new Date(now));
  }

  function choose(fields) {
    if ("when" in fields) fields.day = "";
    filter = { ...filter, ...fields };
    history.replaceState(history.state, "", dashHash(filter));
    if ("show" in fields) return paint();
    costs = BLANK;
    failed = "";
    edges = edgesNow(Date.now());
    load();
    paint();
  }

  function squadMenu(anchor) {
    const others = [...new Set(state.cards.map((card) => card.project || NONE))].filter((id) => !state.projects.some((each) => each.id === id));
    const items = [...state.projects.map((each) => each.id), ...others].map((id) => {
      const name = squadName(id, state.projects);
      return { label: name, icon: id === NONE ? undefined : squadBadge(id, name), on: id === filter.squad, run: () => choose({ squad: id }) };
    });
    openMenu({ anchor, label: t("Squad|one"), groups: [{ items }], search: true, placeholder: t("Search…"), empty: t("No matches") });
  }

  const paintChips = painter(chips, ({ squad, day, when }) => [
    chip("squad", t("Squad|one"), squad, squadMenu, squad ? () => choose({ squad: "" }) : null),
    day ? chip("day", t("Day"), day, null, () => choose({ day: "" })) : null,
    squad || day ? h("button.au-reset", { type: "button", onclick: () => choose({ squad: "", day: "" }) }, t("Clear")) : null,
    h("span.grow"),
    chip("when", t("Period"), when, (anchor) => periodMenu(chips, anchor, { when: filter.when, choose, search: true, placeholder: t("Search…"), empty: t("No matches") }), null),
  ]);

  function paintResults(cards, now) {
    const deliveries = deliveriesOf(cards);
    const span = spanOf(filter, edges, now);
    const before = beforeOf(span, now);
    const values = valuesOf(deliveries, span, costs.told);
    const earlier = before ? valuesOf(deliveries, before, costs.earlier) : {};
    const slice = sliceOf(filter, edges);
    const series = seriesOf(filter.show, edges, deliveries, bars.of === barsKey() ? bars.all : null) || edges.slice(1).map(() => null);
    const { told } = costs;
    paintTiles({
      values,
      changes: Object.fromEntries(METRICS.map((metric) => [metric, changeOf(metric, values[metric], earlier[metric])])),
      days: before?.days || 0,
      show: filter.show,
      charted: edges.length > 0,
      cost: { loading: !told && !failed, failed, unpriced: told?.unpriced || 0, partial: Boolean(told && !told.whole), alike: !told?.unpriced && !costs.earlier?.unpriced && Boolean(told?.whole) },
    });
    chart.element.hidden = !edges.length;
    if (edges.length) paintChart({ edges, show: filter.show, series, chosen: slice ? edges.indexOf(slice.since) : -1 });
  }

  function paint() {
    const now = Date.now();
    const cards = inSquad(state.cards, filter.squad);
    const slice = sliceOf(filter, edges);
    if (!moving.isConnected) replace(body, part(t("Now"), moving, waiting), part(t("Results"), h("div.dash-results", {}, figures, chart.element)), part(t("Squads"), teams));
    paintChips({ squad: filter.squad && squadName(filter.squad, state.projects), day: slice ? spanName(edges, edges.indexOf(slice.since)) : "", when: periodName(filter.when) });
    paintFlow(flowOf(cards, now));
    paintWaiting({ whole, rows: attentionOf(cards, now).map((each) => rowOf(each, squadName(each.card.project || NONE, state.projects))) });
    paintResults(cards, now);
    const all = squadsOf(cards, state.projects, { span: spanOf(filter, edges, now), told: costs.told, month: costs.month });
    paintSquads({ all: filter.squad ? all.filter((each) => each.id === filter.squad) : all, chosen: filter.squad, cost: { loading: !costs.told && !failed } });
  }

  async function read(path, last) {
    let found = null;
    for (let round = 0; round < ROUNDS && last() && !found?.whole; round++) found = await api("GET", path);
    return found;
  }

  async function load() {
    asking += 1;
    const ticket = asking;
    const last = () => ticket === asking;
    const now = Date.now();
    const span = spanOf(filter, edges, now);
    const before = beforeOf(span, now);
    const limited = state.projects.some((each) => each.limit > 0);
    const of = barsKey();
    try {
      const told = await read(costPath(filter.squad, span, edges), last);
      const [earlier, month] = await Promise.all([before && read(costPath(filter.squad, before), last), limited && read(costPath("", monthOf(now)), last)]);
      if (!last()) return;
      costs = { told, earlier: earlier || null, month: month || null };
      bars = { of, all: told.bars };
      oldest = Math.min(oldest, told.oldest ?? Infinity);
      failed = "";
    } catch (error) {
      if (!last()) return;
      costs = BLANK;
      failed = error.message || String(error);
    }
    update();
  }

  function update() {
    if (!state.ready) return;
    const wanted = edgesNow(Date.now());
    if (!asking || String(wanted) !== String(edges)) {
      edges = wanted;
      load();
    }
    paint();
  }

  const seen = () => document.visibilityState !== "hidden" && asking && load();
  const timer = setInterval(seen, FRESH);
  document.addEventListener("visibilitychange", seen);
  return {
    update,
    destroy: () => {
      asking += 1;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", seen);
    },
  };
}
