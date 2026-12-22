import { h } from "./dom.js";
import { detail, inline, lead, rest } from "./planparts.js";

const BARE = new Set(["plan", "the plan", "implementation plan"]);

export function planName(item) {
  if (typeof item?.outline?.title === "string") return item.outline.title;
  const found = String(item?.plan ?? "").match(/^#\s+(.+)$/m);
  const title = found ? found[1].trim() : "";
  return BARE.has(title.toLowerCase().replace(/:$/, "")) ? "" : title;
}

const texts = (list) => (Array.isArray(list) ? list.map((each) => (typeof each === "string" ? each : "")) : []);
const parts = (list) => (Array.isArray(list) ? list.map((each) => ({ title: String(each?.title ?? ""), text: String(each?.text ?? "") })).filter((part) => part.title || part.text) : []);

export function outlineOf(item) {
  const outline = item?.outline;
  const details = texts(outline?.details);
  const steps = texts(outline?.steps).map((text, from) => ({ from, text, detail: details[from] || "" })).filter((step) => step.text.trim());
  if (!steps.length) return null;
  const said = (name) => (typeof outline[name] === "string" ? outline[name] : "");
  return { goal: said("goal"), heading: said("heading"), before: parts(outline.before), steps, after: parts(outline.after) };
}

export function planBody(item) {
  const outline = outlineOf(item);
  if (!outline) return null;
  return h(
    "div.pv-body",
    {},
    lead(outline),
    h(
      "ol.pv-steps",
      {},
      outline.steps.map((step, index) => h("li", {}, h("span.pv-n", {}, String(index + 1)), h("span.pv-text", { html: inline(step.text) }), detail(`${item.id}:step:${step.from}`, step.detail))),
    ),
    rest(outline, item.id),
  );
}
