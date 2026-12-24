import { api, open, state } from "./app.js";
import { dateOf, edgesOf, measured, periodName, sliceOf, spanName } from "./auditquery.js";
import { squadBadge } from "./avatar.js";
import { attention, flow, kindOf, rowOf, SHOWN, squads, tiles, TITLES } from "./dashparts.js";
import { beforeOf, costPath, dashHash, monthOf, readDash, spanOf } from "./dashquery.js";
import { attentionOf, changeOf, deliveriesOf, failuresOf, flowOf, GROUPS, inSquad, METRICS, seriesOf, squadName, squadsOf, valuesOf } from "./dashview.js";
import { h, replace } from "./dom.js";
import { chip, periodMenu } from "./filterchips.js";
import { openMenu } from "./menu.js";
import { repaint, waitingLines } from "./setkit.js";
import { usageChart } from "./spendingchart.js";
import { NONE } from "./spendingquery.js";
import { usualOf } from "./stays.js";
import { t } from "./words.js";

const FRESH = 30_000;
const ROUNDS = 20;
const BLANK = { span: "", bars: "", told: null, earlier: null, failed: "" };

const seen = () => document.visibilityState !== "hidden";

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
  let held = BLANK;
  let monthly = { since: 0, told: null };
  let edges = [];
  let oldest = Infinity;
  let whole = false;
  let asking = 0;
  let asked = "";
  let busy = false;

  const chips = h("div.au-chips", { role: "group", "aria-label": t("Filters") });
  const [moving, waiting, teams] = ["div", "div", "div"].map((tag) => h(tag));
  const chart = usageChart((at) => choose({ day: at < 0 ? "" : dateOf(edges[at]) }));
  const part = (name, ...inside) => h("section", { "aria-label": name }, h("h2.ug-name", {}, name), inside);
  const body = h("div.dash-body", {}, waitingLines(6));
  root.append(h("section.dash", { "aria-label": t("Dashboard") }, h("div.dash-in", {}, chips, body)));

  const paintFlow = painter(moving, flow);
  const paintWaiting = painter(waiting, (told) => attention(told, { go: (id) => open({ name: "card", id }), more }));
  const groups = Object.keys(GROUPS).map((id) => {
    const figures = h("div");
    const acts = { pick: (show) => choose({ show }), again: () => load() };
    return { id, box: h("div.dash-results", {}, figures), paint: painter(figures, (told) => tiles(id, told, acts)) };
  });
  const paintSquads = painter(teams, (told) => squads(told, (squad) => choose({ squad })));
  const paintChart = onChange(({ show, series, chosen }) => chart.show(edges, { parts: [{ id: show, look: "hue-0" }], bars: series.map((each) => [each]) }, { chosen, nameOf: () => kindOf(show).name(), kind: kindOf(show) }));

  const spanKey = (now) => JSON.stringify([filter.squad, spanOf(filter, edges, now)]);
  const barsKey = () => JSON.stringify([filter.squad, edges]);

  function more() {
    whole = true;
    paint();
    waiting.querySelectorAll(".dash-row")[SHOWN]?.focus();
  }

  function edgesNow(now) {
    if (!measured(filter.when)) return edgesOf(filter.when, null, new Date(now));
    const from = deliveriesOf(inSquad(state.cards, filter.squad)).reduce((least, each) => Math.min(least, each.at), oldest);
    return edgesOf(filter.when, Number.isFinite(from) ? from : null, new Date(now));
  }

  function choose(fields) {
    if ("when" in fields) fields.day = "";
    filter = { ...filter, ...fields };
    history.replaceState(history.state, "", dashHash(filter));
    update();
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

  function paintResults(tasks, { told, earlier, failed }, now) {
    const span = spanOf(filter, edges, now);
    const before = beforeOf(span, now);
    const work = told?.work?.total || null;
    const values = valuesOf(tasks, span, told, work);
    const former = before ? valuesOf(tasks, before, earlier, earlier?.work?.total) : {};
    const slice = sliceOf(filter, edges);
    const series = seriesOf(filter.show, edges, tasks, held.bars === barsKey() ? held.told : null) || edges.slice(1).map(() => null);
    const shown = {
      values,
      work,
      changes: Object.fromEntries(METRICS.map((metric) => [metric, changeOf(metric, values[metric], former[metric])])),
      show: filter.show,
      charted: edges.length > 0,
      cost: { loading: !told && !failed, failed, unpriced: told?.unpriced || 0, partial: Boolean(told && !told.whole), alike: [told, earlier].every((each) => each?.whole && !each.unpriced) },
    };
    for (const { id, box, paint: draw } of groups) {
      draw(shown);
      if (GROUPS[id].includes(filter.show) && chart.element.parentNode !== box) box.append(chart.element);
    }
    chart.element.hidden = !edges.length;
    if (edges.length) paintChart({ edges, show: filter.show, series, chosen: slice ? edges.indexOf(slice.since) : -1 });
  }

  function paint() {
    const now = Date.now();
    const cards = inSquad(state.cards, filter.squad);
    const deliveries = deliveriesOf(cards);
    const usual = usualOf(cards, now);
    const costs = held.span === spanKey(now) ? held : BLANK;
    const slice = sliceOf(filter, edges);
    if (!moving.isConnected) replace(body, part(t("Now"), moving, waiting), ...groups.map(({ id, box }) => part(TITLES[id](), box)), part(t("Squads"), teams));
    paintChips({ squad: filter.squad && squadName(filter.squad, state.projects), day: slice ? spanName(edges, edges.indexOf(slice.since)) : "", when: periodName(filter.when) });
    paintFlow(flowOf(cards, { usual, deliveries, now }));
    paintWaiting({ whole, rows: attentionOf(cards, { usual, now }).map((each) => rowOf(each, squadName(each.card.project || NONE, state.projects))) });
    paintResults({ deliveries, failures: failuresOf(cards) }, costs, now);
    const all = squadsOf(cards, state.projects, { deliveries, span: spanOf(filter, edges, now), told: costs.told, month: monthly.since === monthOf(now).since ? monthly.told : null });
    paintSquads({ all: filter.squad ? all.filter((each) => each.id === filter.squad) : all, chosen: filter.squad, cost: { loading: !costs.told && !costs.failed } });
  }

  async function load(rounds = ROUNDS) {
    asking += 1;
    busy = true;
    const ticket = asking;
    const last = () => ticket === asking;
    const now = Date.now();
    const [span, bars] = [spanKey(now), barsKey()];
    const before = beforeOf(spanOf(filter, edges, now), now);
    const limited = state.projects.some((each) => each.limit > 0);
    const month = monthOf(now);
    let [paused, lost] = [false, false];
    const read = async (path, wanted = () => !lost) => {
      let found = null;
      for (let round = 0; round < rounds && last() && wanted() && !paused && !found?.whole; round++) {
        if (seen()) found = await api("GET", path);
        else paused = true;
      }
      return found;
    };
    const aside = (path, wanted) => read(path, wanted).catch(() => null);
    const limits = async () => {
      const told = limited ? await aside(costPath("", month), () => true) : null;
      if (!last() || paused) return;
      monthly = { since: month.since, told };
      paint();
    };
    asked = span + bars;
    try {
      const [told, earlier] = await Promise.all([read(costPath(filter.squad, spanOf(filter, edges, now), edges, true)), before ? aside(costPath(filter.squad, before, [], true)) : null, limits()]);
      if (!last()) return;
      if (paused) asked = "";
      else {
        held = { span, bars, told, earlier, failed: "" };
        oldest = told.whole ? (told.oldest ?? Infinity) : Math.min(oldest, told.oldest ?? Infinity);
      }
    } catch (error) {
      if (!last()) return;
      lost = true;
      held = { ...BLANK, span, failed: error.message || String(error) };
    }
    busy = false;
    update();
  }

  function update() {
    if (!state.ready) return;
    const now = Date.now();
    edges = edgesNow(now);
    if (seen() && asked !== spanKey(now) + barsKey()) load();
    paint();
  }

  function refresh() {
    if (!state.ready || !seen()) return;
    const before = asking;
    update();
    if (asking === before && !busy) load(1);
  }

  const timer = setInterval(refresh, FRESH);
  document.addEventListener("visibilitychange", refresh);
  return {
    update,
    foot: null,
    destroy: () => {
      asking += 1;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    },
  };
}
