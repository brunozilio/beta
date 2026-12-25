import { h, split } from "./dom.js";
import { glyph } from "./glyphs.js";
import { t } from "./words.js";

export function clustersOf(map, files) {
  if (!map?.clusters?.length || !files.length) return [];
  const present = new Map(files.map((file) => [file.path, file]));
  const each = (cluster) => {
    const own = (cluster.files || []).filter((path) => present.has(path)).map((path) => present.get(path));
    return { ...cluster, name: cluster.other ? t("Other changes") : cluster.name, files: own, stale: cluster.stale || [], flows: cluster.flows || [], touches: cluster.touches || [], captures: cluster.captures || [], changes: cluster.changes || [], uncaptured: cluster.uncaptured ?? null };
  };
  return map.clusters.map(each).filter((cluster) => cluster.files.length);
}

export function awaitedOf(map) {
  const paths = (map?.clusters || []).flatMap((cluster) => cluster.files || []);
  return clustersOf(map, paths.map((path) => ({ path, added: 0, removed: 0, text: "" })));
}

export function awaitedView(files, viewed) {
  const first = files.find((file) => !viewed(file.path)) || files[0];
  const bars = () => h("div.rv-fold.rv-awaited", {}, h("i"), h("i"), h("i"), h("i"));
  const row = (file) => {
    const { base, dir } = split(file.path);
    const path = h("span.rv-path", {}, dir ? h("span", {}, `${dir}/`) : null, base);
    return h(`article.rv-file${file === first ? ".open" : ""}`, {}, h("header.rv-file-head", {}, h("div.rv-file-toggle", {}, h("span.rv-caret", { "aria-hidden": "true" }, glyph("chevron", 12)), path)), file === first ? bars() : null);
  };
  return h("div.rv-files", { "aria-busy": "true" }, files.map(row));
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

export function changesView(cluster) {
  if (!cluster?.changes.length) return null;
  return h("section.rv-changes", {}, h("h2.rv-label", {}, t("What changes")), h("ul.rv-bullets", {}, cluster.changes.map((line) => h("li", {}, line))));
}

export function uncapturedView(cluster) {
  if (typeof cluster?.uncaptured !== "string") return null;
  return h("section.rv-uncaptured", {}, h("h2.rv-label", {}, t("No capture of this screen")), cluster.uncaptured ? h("p", {}, cluster.uncaptured) : null);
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

export function tabsView({ cluster, tab, onTab, seen, waiting = false }) {
  const count = cluster.files.length;
  return h(
    "div.rv-tabs",
    { role: "tablist", "aria-label": cluster.name },
    tabsOf(cluster).map(([id, label]) => h(`button.rv-tab${id === tab ? ".on" : ""}`, { type: "button", role: "tab", "aria-selected": String(id === tab), onclick: () => onTab(id) }, label())),
    h(`span.rv-count-viewed${!waiting && seen === count ? ".all" : ""}`, { "aria-live": "polite" }, waiting ? t("Loading the code…") : t("{} of {} viewed", seen, count)),
  );
}
