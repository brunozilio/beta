import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { many, t } from "./words.js";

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

export function waiting(clusters, files, viewed) {
  if (clusters.length) {
    const count = left(clusters, viewed);
    return count ? many("{} cluster left", "{} clusters left", count) : "";
  }
  const count = files.filter((file) => !viewed(file.path)).length;
  return count ? many("{} file left", "{} files left", count) : "";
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

export function railView({ clusters, picked, start, viewed, onPick }) {
  return h(
    "nav.rv-clusters",
    { "aria-label": t("Clusters") },
    h("h2.rv-label", {}, t("Clusters")),
    h(
      "ol.rv-cluster-list",
      {},
      clusters.map((cluster, index) => {
        const done = reviewed(cluster, viewed);
        return h(
          "li",
          {},
          h(
            `button.rv-cluster${index === picked ? ".on" : ""}`,
            { type: "button", title: cluster.name, "aria-current": index === picked ? "true" : null, onclick: () => onPick(index) },
            h(`span.rv-cluster-i${done ? ".done" : ""}`, { "aria-label": done ? t("Reviewed") : null }, glyph(done ? "done" : "box", 16)),
            h(`span.rv-cluster-name${cluster.other ? ".other" : ""}`, {}, cluster.name),
            index === start && clusters.length > 1 ? h("span.rv-start", {}, t("Start here")) : null,
          ),
        );
      }),
    ),
  );
}

export function changesView(cluster) {
  if (!cluster?.changes.length) return null;
  return h("section.rv-changes", {}, h("h2.rv-label", {}, t("What changes")), h("ul.rv-bullets", {}, cluster.changes.map((line) => h("li", {}, line))));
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
