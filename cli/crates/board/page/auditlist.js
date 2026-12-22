import { auditDetail, actText, dayName, outcomeMark } from "./auditview.js";
import { LOGO } from "./brand.js";
import { avatar } from "./avatar.js";
import { h, replace } from "./dom.js";
import { hourOf } from "./figures.js";
import { t } from "./words.js";

export const BLOCK = 50;
const NEAR = "900px 0px";

export function blocksOf(lines, size = BLOCK) {
  return Array.from({ length: Math.ceil(lines.length / size) }, (_, at) => lines.slice(at * size, (at + 1) * size));
}

function face(entry, known) {
  if (entry.who === "agent") return h("img.au-face", { src: LOGO, alt: "" });
  return avatar({ id: entry.who, name: entry.name || entry.who || "—" }, { tag: "span.avatar.au-face", people: known.people() });
}

export function auditList(root, { known, open, more }) {
  const element = h("div.au-rows", { onkeydown: steer });
  const end = h("div.au-end");
  const near = new IntersectionObserver(seen, { root, rootMargin: NEAR });
  const last = new IntersectionObserver((all) => all.some((each) => each.isIntersecting) && more(), { root, rootMargin: NEAR });
  const blocks = new Map();
  const shown = new Set();
  let before = "";

  function steer(event) {
    const row = event.target.closest?.(".au-row");
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!row || !by) return;
    event.preventDefault();
    const all = [...element.querySelectorAll(".au-row")];
    const next = all[all.indexOf(row) + by];
    next?.focus();
    next?.scrollIntoView({ block: "nearest" });
  }

  function row({ entry, day }) {
    const button = h("button.au-row", { type: "button", "aria-expanded": String(shown.has(entry)), onclick: () => turn(entry, button) }, h("time", { datetime: entry.at ? new Date(entry.at).toISOString() : null }, entry.at ? hourOf(entry.at) : "—"), face(entry, known), h("span", {}, actText(entry, known)), outcomeMark(entry), h("small", {}, entry.via));
    return [day ? h("h2", {}, day) : null, button, shown.has(entry) ? auditDetail(entry, known, open) : null];
  }

  function turn(entry, button) {
    const opening = !shown.has(entry);
    button.setAttribute("aria-expanded", String(opening));
    if (opening) {
      shown.add(entry);
      return button.after(auditDetail(entry, known, open));
    }
    shown.delete(entry);
    button.nextElementSibling?.remove();
  }

  function draw(block) {
    if (block.childNodes.length) return;
    replace(block, blocks.get(block).map(row));
    block.style.height = "";
  }

  function seen(changes) {
    for (const { target, isIntersecting } of changes) {
      if (isIntersecting) draw(target);
      else if (target.childNodes.length && !target.contains(document.activeElement)) {
        target.style.height = `${target.offsetHeight}px`;
        replace(target);
      }
    }
  }

  function add(lines) {
    for (const some of blocksOf(lines)) {
      const block = h("div.au-block");
      const rows = some.map((entry) => {
        const day = entry.at ? new Date(entry.at).toDateString() : "";
        const named = day && day !== before ? dayName(entry.at) : "";
        before = day || before;
        return { entry, day: named };
      });
      blocks.set(block, rows);
      end.before(block);
      draw(block);
      near.observe(block);
    }
  }

  function watch() {
    last.unobserve(end);
    last.observe(end);
  }

  function clear() {
    near.disconnect();
    last.disconnect();
    blocks.clear();
    shown.clear();
    before = "";
    replace(element, end);
  }

  clear();
  return {
    element,
    add,
    clear,
    end: (...what) => replace(end, ...what),
    watch,
    stop: () => last.disconnect(),
    destroy: () => (near.disconnect(), last.disconnect()),
  };
}
