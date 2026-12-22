import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { markdown } from "./md.js";
import { t } from "./words.js";

const opened = new Set();

export function inline(text) {
  return markdown(text).replace(/^<p>([\s\S]*)<\/p>\s*$/, "$1");
}

export function led(text) {
  return inline(text).replace(/^<strong>(.+?):?<\/strong>:?\s*(?=\S)/, '<strong class="pv-lead">$1</strong>');
}

const titled = (title) => (title === "Steps" ? t("Steps") : inline(title));

function turning(key, body, named) {
  const caret = h("span.tl-caret", {}, glyph("chevron", 12));
  const button = h(named ? "button.pv-fold" : "button.pv-more", { type: "button", "aria-label": named ? null : t("Details"), onclick: () => (opened.has(key) ? opened.delete(key) : opened.add(key), paint()) }, named, caret);
  const paint = () => {
    body.hidden = !opened.has(key);
    button.setAttribute("aria-expanded", String(opened.has(key)));
    caret.classList.toggle("open", opened.has(key));
  };
  paint();
  return button;
}

const prose = (text) => h("div.prose.pv-prose", { html: markdown(text) });

export function openPart({ title, text }) {
  return h("section.pv-part", {}, title ? h("h3.pv-title", { html: titled(title) }) : null, text ? prose(text) : null);
}

function shutPart(key, { title, text }) {
  if (!title || !text) return openPart({ title, text });
  const body = prose(text);
  return h("section.pv-shut", {}, h("h3", {}, turning(key, body, h("span", { html: titled(title) }))), body);
}

export function detail(key, text) {
  if (!text) return [];
  const body = h("div.prose.pv-prose.pv-detail", { html: markdown(text) });
  return [turning(key, body, null), body];
}

export function lead(outline) {
  return [
    outline.goal ? h("p.pv-goal", { html: inline(outline.goal) }) : null,
    outline.before.map(openPart),
    outline.heading && outline.before.length ? h("h3.pv-title", { html: titled(outline.heading) }) : null,
  ];
}

export function rest(outline, id) {
  const loose = outline.after.filter((part) => !part.title);
  const named = outline.after.map((part, at) => [part, at]).filter(([part]) => part.title);
  return [loose.map(openPart), named.length ? h("div.pv-rest", {}, named.map(([part, at]) => shutPart(`${id}:after:${at}`, part))) : null];
}
