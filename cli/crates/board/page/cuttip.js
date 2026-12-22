import { copyButton } from "./diffblock.js";
import { h } from "./dom.js";

const EDGE = 8;
const LEAD = 24;
const ROW = 32;

export function rowOf(node, root) {
  const { left, top, bottom } = node.getBoundingClientRect();
  const row = { left, top, bottom };
  for (let at = node.parentElement; at && at !== root; at = at.parentElement) {
    const box = at.getBoundingClientRect();
    if (box.bottom - box.top > bottom - top + ROW) break;
    row.top = Math.min(row.top, box.top);
    row.bottom = Math.max(row.bottom, box.bottom);
  }
  return row;
}

export function cutAt(row, x, size, room, over = false) {
  const below = room.height - EDGE - row.bottom;
  const above = row.top - EDGE;
  const up = over ? size.height <= above || above > below : size.height > below && above > below;
  const wanted = x === null ? row.left : Math.max(row.left, x - LEAD);
  return { left: Math.max(EDGE, Math.min(wanted, room.width - EDGE - size.width)), up, free: up ? above : below };
}

export function putBy(element, cuts, x, root) {
  const rows = cuts.map((node) => rowOf(node, root));
  const row = { left: Math.min(...rows.map((each) => each.left)), top: Math.min(...rows.map((each) => each.top)), bottom: Math.max(...rows.map((each) => each.bottom)) };
  const spot = cutAt(row, x, { width: element.offsetWidth, height: element.offsetHeight }, { width: window.innerWidth, height: window.innerHeight }, cuts[0].closest("[data-side]")?.dataset.side === "top");
  element.classList.toggle("up", spot.up);
  element.style.setProperty("--tip-free", `${spot.free}px`);
  Object.assign(element.style, { left: `${spot.left}px`, top: spot.up ? "auto" : `${row.bottom}px`, bottom: spot.up ? `${window.innerHeight - row.top}px` : "auto" });
}

export function cutTip({ parts, more, copied, instant }) {
  const copy = copyButton(copied);
  copy.addEventListener("mousedown", (event) => event.preventDefault());
  const texts = parts.map(({ text, code }) => h(`span.tip-part${code ? ".code" : ""}`, {}, text));
  const element = h(`div.tip.whole${instant ? ".instant" : ""}`, { onkeydown: (event) => event.stopPropagation() }, h("div.tip-in", {}, h("div.tip-text", {}, texts, more ? h("span.tip-part.more", {}, more) : null), copy));
  element.reach = copy;
  return element;
}
