import { h } from "./dom.js";
import { markdown } from "./md.js";
import { mark } from "./taskmarks.js";
import { t } from "./words.js";

const BARE = new Set(["plan", "the plan", "implementation plan"]);

export function planName(item) {
  if (typeof item?.outline?.title === "string") return item.outline.title;
  const found = String(item?.plan ?? "").match(/^#\s+(.+)$/m);
  const title = found ? found[1].trim() : "";
  return BARE.has(title.toLowerCase().replace(/:$/, "")) ? "" : title;
}

export function outlineOf(item) {
  const outline = item?.outline;
  const steps = Array.isArray(outline?.steps) ? outline.steps.filter((step) => typeof step === "string" && step.trim()) : [];
  if (!steps.length) return null;
  const files = Array.isArray(outline.files) ? outline.files.filter((file) => typeof file === "string" && file) : [];
  return { goal: typeof outline.goal === "string" ? outline.goal : "", steps, files };
}

export function inline(text) {
  return markdown(text).replace(/^<p>([\s\S]*)<\/p>\s*$/, "$1");
}

export function filesView(files) {
  if (!files.length) return null;
  return h("ul.pv-files", { "aria-label": t("Files it expects to touch") }, files.map((file) => h("li.code", { title: file }, mark("doc", 14), h("span", {}, file))));
}

export function planBody(item) {
  const outline = outlineOf(item);
  if (!outline) return null;
  return h(
    "div.pv-body",
    {},
    outline.goal ? h("p.pv-goal", { html: inline(outline.goal) }) : null,
    h(
      "ol.pv-steps",
      {},
      outline.steps.map((step, index) => h("li", {}, h("span.pv-n", {}, String(index + 1)), h("span.pv-text", { html: inline(step) }))),
    ),
    filesView(outline.files),
  );
}
