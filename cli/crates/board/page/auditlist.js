import { folded, groupText, wayName } from "./auditacts.js";
import { auditDetail, actText, dayName, outcomeMark } from "./auditview.js";
import { LOGO } from "./brand.js";
import { avatar } from "./avatar.js";
import { h, replace } from "./dom.js";
import { hourOf } from "./figures.js";
import { many, t } from "./words.js";

export const BLOCK = 50;
const NEAR = "900px 0px";

export function blocksOf(lines, size = BLOCK) {
  return Array.from({ length: Math.ceil(lines.length / size) }, (_, at) => lines.slice(at * size, (at + 1) * size));
}

function face(entry, known) {
  if (entry.own || entry.agent || ["agent", "server", "daemon"].includes(entry.who)) return h("img.au-face", { src: LOGO, alt: "" });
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
  let tail = null;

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

  function line(entry) {
    const button = h("button.au-row", { type: "button", "aria-expanded": String(shown.has(entry)), onclick: () => turn(entry, button, () => auditDetail(entry, known, open)) }, h("time", { datetime: entry.at ? new Date(entry.at).toISOString() : null }, entry.at ? hourOf(entry.at) : "—"), face(entry, known), h("span", {}, actText(entry, known)), outcomeMark(entry), h("small", {}, wayName(entry.via)));
    return [button, shown.has(entry) ? auditDetail(entry, known, open) : null];
  }

  function inside(group) {
    return h("div.au-group", {}, group.entries.map(line));
  }

  function gathered(group) {
    const [newest] = group.entries;
    const press = () => turn(group, button, () => inside(group));
    const button = h("button.au-row", { type: "button", "aria-expanded": String(shown.has(group)), onclick: press }, h("time", { datetime: new Date(newest.at).toISOString() }, hourOf(newest.at)), face(newest, known), h("span", {}, h("strong", {}, t("Server")), ` ${groupText(group.entries)}`), h("i.au-times", { "aria-label": many("{} record", "{} records", group.entries.length) }, `${group.entries.length}×`));
    return [button, shown.has(group) ? inside(group) : null];
  }

  function row(group) {
    return [group.day ? h("h2", {}, group.day) : null, group.entries.length > 1 ? gathered(group) : line(group.entries[0])];
  }

  function turn(entry, button, draw) {
    const opening = !shown.has(entry);
    button.setAttribute("aria-expanded", String(opening));
    if (opening) {
      shown.add(entry);
      return button.after(draw());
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
    const size = tail?.group.entries.length;
    const groups = folded(lines, tail?.group);
    if (tail && tail.group.entries.length > size && tail.block.childNodes.length) replace(tail.block, blocks.get(tail.block).map(row));
    for (const some of blocksOf(groups)) {
      const block = h("div.au-block");
      for (const group of some) {
        const { at } = group.entries[0];
        const day = at ? new Date(at).toDateString() : "";
        group.day = day && day !== before ? dayName(at) : "";
        before = day || before;
      }
      blocks.set(block, some);
      tail = { block, group: some.at(-1) };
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
    tail = null;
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
