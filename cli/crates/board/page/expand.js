import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { many, t } from "./words.js";

export const STEP = 20;

function unchanged(count) {
  return many("{} unchanged line", "{} unchanged lines", count);
}

export function expander({ gap, top = false, load, line }) {
  const above = h("div.cgap-lines");
  const below = h("div.cgap-lines");
  const holder = h("div.cgap-zone", {}, above, h("div.cgap-slot"), below);
  let from = gap.from;
  let to = gap.to;
  let busy = false;

  const rows = (lines, start) => lines.map((text, at) => line(start + at, text));

  async function reveal(way) {
    if (busy) return;
    busy = true;
    const focused = holder.contains(document.activeElement);
    holder.children[1].firstElementChild?.setAttribute("aria-busy", "true");
    const left = to - from + 1;
    const count = way === "all" ? left : Math.min(STEP, left);
    const start = way === "up" ? to - count + 1 : from;
    try {
      const found = await load(start, count);
      const lines = (found.lines || []).slice(0, count);
      if (way === "up") {
        below.replaceChildren(...rows(lines, start), ...below.children);
        to -= count;
      } else {
        above.append(...rows(lines, start));
        from += count;
      }
      if (lines.length < count) to = from - 1;
      busy = false;
      paint();
    } catch {
      busy = false;
      paint(t("Couldn't load these lines"));
    }
    if (focused) (holder.querySelector(`[data-way="${way}"]`) || holder.querySelector("button"))?.focus();
  }

  function go(way, label, mark) {
    return h("button.cgap-go", { type: "button", "data-way": way, "aria-label": label, "data-tip": label, onclick: () => reveal(way) }, glyph(mark, 14));
  }

  function paint(failed = "") {
    const left = to - from + 1;
    const slot = holder.children[1];
    if (left <= 0) return slot.replaceChildren();
    const count = h(`span.cgap-n${failed ? ".bad" : ""}`, {}, failed || unchanged(left));
    if (left <= STEP)
      return slot.replaceChildren(h("button.cgap.all", { type: "button", "data-way": "all", "aria-label": t("Show {}", unchanged(left)), onclick: () => reveal("all") }, h("span.cgap-i", {}, glyph("unfold", 14)), count, gap.context ? h("span.cgap-c", {}, gap.context) : null));
    const ways = [
      top ? null : go("down", t("Show {} more lines below", STEP), "down"),
      gap.to === null ? null : go("up", t("Show {} more lines above", STEP), "up"),
    ];
    slot.replaceChildren(h("div.cgap", { role: "group", "aria-label": unchanged(left) }, h("span.cgap-i.ways", {}, ways), count, gap.context ? h("span.cgap-c", {}, gap.context) : null));
  }

  if (to === null) {
    load(from, 0).then(
      (found) => {
        to = Number(found.total) || 0;
        paint();
      },
      () => {
        to = from - 1;
      },
    );
  } else paint();
  return holder;
}
