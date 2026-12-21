import { h, icon, replace } from "./dom.js";
import { t } from "./words.js";

const GAP = 6;
const EDGE = 8;

export function filtered(groups, query) {
  const wanted = String(query || "").trim().toLowerCase();
  if (!wanted) return groups;
  return groups
    .map((group) => ({ ...group, items: group.items.filter((item) => `${item.label} ${item.note || ""}`.toLowerCase().includes(wanted)) }))
    .filter((group) => group.items.length);
}

export function moved(at, key, count) {
  if (!count) return -1;
  if (key === "ArrowDown") return at < 0 ? 0 : (at + 1) % count;
  if (key === "ArrowUp") return at < 0 ? count - 1 : (at - 1 + count) % count;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return at;
}

export function firstAt(rows, searching) {
  if (searching || !rows.length) return rows.length ? 0 : -1;
  return Math.max(0, rows.findIndex((item) => item.on));
}

export function placed(from, size, room, side) {
  const below = room.height - from.bottom - GAP - EDGE;
  const up = side === "top" || (side !== "bottom" && size.height > below && from.top > below);
  const left = Math.min(Math.max(from.left, EDGE), room.width - size.width - EDGE);
  const top = up ? from.top - GAP - size.height : from.bottom + GAP;
  return { left, top: Math.max(top, EDGE), origin: `${up ? "bottom" : "top"} left` };
}

let shown = null;
let made = 0;

export function toggleMenu(options) {
  if (shown && shown.anchor === options.anchor) return shown.close(true);
  openMenu(options);
}

export function openMenu({ anchor, label, groups, head = null, search = false, placeholder = "", side = "bottom", empty = "" }) {
  shown?.close(false);
  const id = `menu-${++made}`;
  let query = "";
  let at = -1;
  let rows = [];
  const list = h("div.sel-list", { role: "listbox", id: `${id}-list`, "aria-label": label, tabindex: search ? null : "-1" });
  const input = search
    ? h("input.sel-input", {
        placeholder,
        "aria-label": label,
        role: "combobox",
        "aria-expanded": "true",
        "aria-controls": `${id}-list`,
        "aria-autocomplete": "list",
        spellcheck: "false",
        oninput: () => {
          query = input.value;
          at = -1;
          paint();
        },
      })
    : null;
  const box = h("div.sel", { role: "dialog", "aria-label": label, onkeydown: key }, input && h("div.sel-field", {}, icon("search"), input), head && h("div.sel-head", {}, head), list);
  const focused = input || list;

  function row(item, index) {
    return h(
      `div.sel-row${item.note ? ".two" : ""}`,
      {
        id: `${id}-${index}`,
        role: "option",
        "aria-selected": String(index === at),
        "aria-checked": item.on === undefined ? null : String(item.on),
        onpointermove: () => index !== at && mark(index),
        onpointerdown: (event) => event.preventDefault(),
        onclick: () => pick(item),
      },
      item.icon ? h("span.sel-icon", {}, icon(item.icon)) : null,
      h("span.sel-label", { lang: item.lang || null }, item.label, item.note ? h("span.sel-note", {}, item.note) : null),
      item.on ? h("span.sel-tick", {}, icon("check")) : null,
    );
  }

  function paint() {
    const groupsShown = filtered(groups, query);
    rows = groupsShown.flatMap((group) => group.items);
    if (at < 0 || at >= rows.length) at = firstAt(rows, Boolean(query));
    let index = 0;
    replace(
      list,
      rows.length
        ? groupsShown.map((group) => h("div", { role: "presentation" }, group.label ? h("div.sel-group", { role: "presentation" }, group.label) : null, group.items.map((item) => row(item, index++))))
        : h("p.sel-none", {}, empty || t("No matches")),
    );
    mark(at);
  }

  function mark(next) {
    at = next;
    for (const each of list.querySelectorAll(".sel-row")) each.setAttribute("aria-selected", String(each.id === `${id}-${at}`));
    const hot = list.querySelector(`#${id}-${at}`);
    if (hot) focused.setAttribute("aria-activedescendant", hot.id);
    else focused.removeAttribute("aria-activedescendant");
    hot?.scrollIntoView({ block: "nearest" });
  }

  function pick(item) {
    close(true);
    item.run();
  }

  function key(event) {
    event.stopPropagation();
    const steps = search ? ["ArrowDown", "ArrowUp"] : ["ArrowDown", "ArrowUp", "Home", "End"];
    if (steps.includes(event.key)) {
      event.preventDefault();
      return mark(moved(at, event.key, rows.length));
    }
    if (event.key === "Enter" || (event.key === " " && !search)) {
      event.preventDefault();
      if (rows[at]) pick(rows[at]);
    } else if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      close(true);
    }
  }

  function outside(event) {
    if (!box.contains(event.target) && !anchor.contains(event.target)) close(false);
  }

  function close(back) {
    if (shown?.box !== box) return;
    shown = null;
    box.remove();
    window.removeEventListener("pointerdown", outside, true);
    window.removeEventListener("resize", leave);
    anchor.setAttribute("aria-expanded", "false");
    if (back && anchor.isConnected) anchor.focus({ preventScroll: true });
  }

  function leave() {
    close(false);
  }

  paint();
  document.body.append(box);
  const spot = placed(anchor.getBoundingClientRect(), { width: box.offsetWidth, height: box.offsetHeight }, { width: window.innerWidth, height: window.innerHeight }, side);
  Object.assign(box.style, { left: `${spot.left}px`, top: `${spot.top}px`, transformOrigin: spot.origin });
  anchor.setAttribute("aria-expanded", "true");
  window.addEventListener("pointerdown", outside, true);
  window.addEventListener("resize", leave);
  focused.focus({ preventScroll: true });
  shown = { anchor, box, close };
  return close;
}
