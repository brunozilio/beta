import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { t } from "./words.js";

export function clustersOf(map, files) {
  if (!map?.clusters?.length || !files.length) return [];
  const present = new Map(files.map((file) => [file.path, file]));
  const each = (cluster) => {
    const own = (cluster.files || []).filter((path) => present.has(path)).map((path) => present.get(path));
    return { ...cluster, name: cluster.other ? t("Other changes") : cluster.name, files: own, stale: cluster.stale || [], flows: cluster.flows || [], touches: cluster.touches || [], captures: cluster.captures || [], changes: cluster.changes || [] };
  };
  return map.clusters.map(each).filter((cluster) => cluster.files.length);
}

export function startOf(map, clusters) {
  const named = map?.clusters?.[map.start]?.name;
  const found = clusters.findIndex((cluster) => !cluster.other && cluster.name === named);
  return found < 0 ? 0 : found;
}

export const reviewed = (cluster, viewed) => cluster.files.every((file) => viewed(file.path));

export function left(clusters, viewed) {
  return clusters.filter((cluster) => !reviewed(cluster, viewed)).length;
}

export function stepped(count, at, by) {
  return Math.min(Math.max(at + by, 0), Math.max(count - 1, 0));
}

export function tabsOf(cluster) {
  const tabs = [["code", () => t("Code")]];
  if (cluster?.captures.length) tabs.push(["preview", () => t("Preview")]);
  if (cluster?.flows.length) tabs.push(["flows", () => t("Flows")]);
  return tabs;
}

export function uncapturedOf(cluster) {
  if (!cluster?.unseen) return null;
  return cluster.uncaptured || t("The agent did not say why");
}

export function changesView(cluster) {
  const changes = cluster?.changes.length
    ? h("section.rv-changes", {}, h("h2.rv-label", {}, t("What changes")), h("ul.rv-bullets", {}, cluster.changes.map((line) => h("li", {}, line))))
    : null;
  const why = uncapturedOf(cluster);
  const warning = why ? h("section.rv-unseen", {}, h("h2.rv-label", {}, glyph("camera", 14), t("No capture of this screen")), h("p", {}, why)) : null;
  return [changes, warning];
}

export function touched(cluster, flow, step) {
  return cluster.touches.some((each) => each.flow === flow.name && each.step === step + 1);
}

export function flowsView(cluster) {
  const touching = cluster.touches.length ? ".touching" : "";
  return h(
    `div.rv-flows${touching}`,
    {},
    cluster.flows.map((flow) =>
      h(
        "section.rv-flow",
        {},
        h("h3", {}, flow.name),
        h(
          "ol",
          {},
          (flow.steps || []).map((step, at) => {
            const on = touched(cluster, flow, at);
            return h(`li${on ? ".touched" : ""}`, { "aria-label": on ? t("{}, changed here", step) : null }, h("i.rv-step", { "aria-hidden": "true" }), h("span", {}, step));
          }),
        ),
      ),
    ),
  );
}

export function tabsView({ cluster, tab, onTab, seen }) {
  const count = cluster.files.length;
  return h(
    "div.rv-tabs",
    { role: "tablist", "aria-label": cluster.name },
    tabsOf(cluster).map(([id, label]) => h(`button.rv-tab${id === tab ? ".on" : ""}`, { type: "button", role: "tab", "aria-selected": String(id === tab), onclick: () => onTab(id) }, label())),
    h(`span.rv-count-viewed${seen === count ? ".all" : ""}`, { "aria-live": "polite" }, t("{} of {} viewed", seen, count)),
  );
}
