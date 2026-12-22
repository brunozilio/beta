import { h } from "./dom.js";
import { STAGES, viewOf } from "./cardview.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const STROKE = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"';

const GLYPHS = {
  draft: '<circle cx="8" cy="8" r="6.2" stroke-dasharray="2.2 2.67"/>',
  wait: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/><path d="M6.5 6.1v3.8M9.5 6.1v3.8"/>',
  fail: '<circle cx="8" cy="8" r="6.3"/><path d="M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2"/>',
  stop: '<rect x="4.5" y="4.5" width="7" height="7" rx="1" fill="currentColor" stroke="none"/>',
  pull: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="12.2" r="1.6"/><path d="M4.2 5.4v5.2M11.8 10.6V7.2a2 2 0 0 0-2-2H8M9.6 3.6L8 5.2l1.6 1.6"/>',
  merged: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="8.4" r="1.6"/><path d="M4.2 5.4v5.2M4.2 5.4c0 2 1.8 3 6 3"/>',
  closed: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="12.2" r="1.6"/><path d="M4.2 5.4v5.2M11.8 10.6V8.4M10.2 2.4l3.2 3.2M13.4 2.4l-3.2 3.2"/>',
  ask: '<circle cx="8" cy="8" r="6.3"/><path d="M6.2 6.3a1.9 1.9 0 0 1 3.7.6c0 1.3-1.9 1.6-1.9 2.8M8 11.7v.1"/>',
  clip: '<path d="M13 7.4l-5.2 5.2a3.1 3.1 0 0 1-4.4-4.4l5.6-5.6a2.1 2.1 0 0 1 3 3L6.5 11a1 1 0 0 1-1.5-1.5l4.8-4.8"/>',
};

export function cardSvg(name, size) {
  return svg(GLYPHS[name], size);
}

function svg(markup, size, view = 16) {
  const span = document.createElement("span");
  span.innerHTML = `<svg width="${size}" height="${size}" viewBox="0 0 ${view} ${view}" ${STROKE} aria-hidden="true">${markup}</svg>`;
  return span.firstElementChild;
}

export function working() {
  return h("span.card-work", { role: "img", "aria-label": t("Working") }, Array.from({ length: 9 }, () => h("i")));
}

export function stageOf(card) {
  if (card.pull?.state === "MERGED") return "shipped";
  return STAGES.find((spec) => spec.id === card.column)?.stage || "brief";
}

export function rowGlyph(card, view) {
  const name = view.glyph;
  if (name === "work") return h("span.row-glyph.g-work", {}, working());
  const look = [`g-${name}`, `k-${view.kind}`, view.tone, view.needs ? "needs" : ""].filter(Boolean).join(" ");
  if (name) return h("span.row-glyph", { class: look }, svg(GLYPHS[name], name === "stop" ? 14 : 16));
  return h("span.row-glyph", {}, stageMark(stageOf(card)));
}

export function stageGlyph(card) {
  const { kind } = viewOf(card);
  return h(`span.row-glyph.k-${kind}`, {}, stageMark(stageOf(card)));
}
