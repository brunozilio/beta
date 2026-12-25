import { h, icon, replace } from "./dom.js";
import { createSheet, sheeted } from "./sheet.js";
import { t } from "./words.js";

const GAP = 6;
const EDGE = 8;
const LEAST = 240;
const MOST = 440;
const LOWEST = 200;
const TICK = 24;
const FADE = 36;
const TWICE = 350;

export function filtered(groups, query) {
  const wanted = String(query || "").trim().toLowerCase();
  if (!wanted) return groups;
  return groups
    .map((group) => ({ ...group, items: group.items.filter((item) => `${item.dim || ""}${item.label} ${item.note || ""} ${item.match || ""} ${typeof item.side === "string" ? item.side : ""}`.toLowerCase().includes(wanted)) }))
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

export function numbered(key, count, query, first = 0) {
  if (query || !/^[0-9]$/.test(key)) return -1;
  const at = Number(key) - first;
  return at >= 0 && at < count ? at : -1;
}

export function early(key, query, first = 0) {
  return !query && /^[0-9]$/.test(key) && Number(key) < first;
}

export function steered(key, at, count, mode) {
  const ends = mode === "menu" ? ["Home", "End"] : [];
  if (["ArrowDown", "ArrowUp", ...ends].includes(key)) return { at: moved(at, key, count) };
  if (mode === "field") {
    if (key === "Escape") return { close: true };
    return (key === "Enter" || key === "Tab") && at >= 0 && at < count ? { pick: at } : null;
  }
  if (key === "Enter" || (key === " " && mode === "menu")) return { pick: at };
  if (key === "Escape" || key === "Tab") return { close: true };
  return null;
}

export function widened(natural, room, least = 0) {
  const from = Math.max(LEAST, least);
  return Math.min(Math.max(Math.ceil(natural), from), Math.max(MOST, from), room.width - 2 * EDGE);
}

export function placed(from, size, room, side) {
  const [vertical, edge] = String(side || "").split("-");
  const above = from.top - GAP - EDGE;
  const below = room.height - from.bottom - GAP - EDGE;
  const up = vertical === "top" ? size.height <= above || above >= below : size.height > below && above > below;
  const wanted = edge === "end" ? from.right - size.width : from.left;
  const left = Math.max(Math.min(wanted, room.width - size.width - EDGE), EDGE);
  const free = Math.min(Math.max(up ? above : below, LOWEST), room.height - 2 * EDGE);
  const height = Math.min(size.height, free);
  const top = up ? Math.max(from.top - GAP - height, EDGE) : Math.min(from.bottom + GAP, room.height - EDGE - height);
  return { left, top, bottom: room.height - top - height, free, up, origin: `${up ? "bottom" : "top"} ${edge === "end" ? "right" : "left"}` };
}

export function hiding(at, seen, whole) {
  return { above: at > 1, below: at + seen < whole - 1 };
}

let shown = null;
let made = 0;

function lister({ label, numbers, first = 0, empty, owner, pick, many = false }) {
  const id = `menu-${++made}`;
  const list = h("div.sel-list", { role: "listbox", onscroll: cue, id: `${id}-list`, "aria-label": label, "aria-multiselectable": many ? "true" : null });
  const kept = { at: -1, rows: [], all: [] };

  function cue() {
    const { above, below } = hiding(list.scrollTop, list.clientHeight, list.scrollHeight);
    list.classList.toggle("above", above);
    list.classList.toggle("below", below);
  }

  function row(item, index) {
    const number = numbers ? kept.all.indexOf(item) + first : -1;
    const glyph = typeof item.icon === "string" ? icon(item.icon) : item.icon?.cloneNode(true);
    return h(
      `div.sel-row${item.note ? ".two" : ""}${item.armed ? ".sure" : ""}`,
      {
        id: `${id}-${index}`,
        role: "option",
        "aria-selected": String(index === kept.at),
        "aria-checked": item.on === undefined ? null : String(item.on),
        "data-side": "top",
        onpointermove: (event) => event.pointerType !== "touch" && index !== kept.at && mark(index),
        onpointerdown: (event) => event.preventDefault(),
        onclick: () => pick(item),
      },
      glyph ? h("span.sel-icon", {}, glyph) : null,
      h(`span.sel-label${item.code ? ".code" : ""}`, { lang: item.lang || null }, item.dim ? h("span.sel-dim", {}, item.dim) : null, item.armed ? item.sure : item.label, item.note ? h("span.sel-note", {}, item.note) : null),
      item.side ? h("span.sel-side", {}, item.side) : null,
      item.on ? h("span.sel-tick", {}, icon("check")) : null,
      number >= 0 && number < 10 ? h("span.sel-num", { "aria-hidden": "true" }, String(number)) : null,
    );
  }

  function paint(groups, query, at) {
    const groupsShown = filtered(groups, query);
    kept.all = groups.flatMap((group) => group.items);
    kept.rows = groupsShown.flatMap((group) => group.items);
    kept.at = at >= 0 && at < kept.rows.length ? at : firstAt(kept.rows, Boolean(query));
    let index = 0;
    replace(
      list,
      kept.rows.length
        ? groupsShown.map((group) => h("div", { role: group.label ? "group" : "presentation", "aria-label": group.label || null }, group.label ? h("div.sel-group", { role: "presentation" }, group.icon?.cloneNode(true), group.label) : null, group.items.map((item) => row(item, index++))))
        : h("p.sel-none", {}, empty || t("No matches")),
    );
    show(kept.at);
    cue();
  }

  function show(next, keyed = false) {
    reveal(mark(next, keyed));
  }

  function mark(next, keyed = false) {
    kept.at = next;
    for (const each of list.querySelectorAll(".sel-row")) {
      const on = each.id === `${id}-${next}`;
      each.setAttribute("aria-selected", String(on));
      each.classList.toggle("whole", on && keyed);
    }
    const hot = list.querySelector(`#${id}-${next}`);
    if (hot) owner().setAttribute("aria-activedescendant", hot.id);
    else owner().removeAttribute("aria-activedescendant");
    return hot;
  }

  function reveal(row) {
    if (!row) return;
    const view = list.getBoundingClientRect();
    const spot = row.getBoundingClientRect();
    const fade = list.classList.contains("above") || list.classList.contains("below") ? FADE : 0;
    const past = spot.bottom - (view.bottom - fade);
    const short = spot.top - (view.top + fade);
    if (short < 0) list.scrollTop += short;
    else if (past > 0) list.scrollTop += Math.min(past, short);
  }

  return { list, kept, paint, show, cue };
}

function put(box, anchor, side) {
  box.style.setProperty("--sel-free", "100dvh");
  const room = { width: window.innerWidth, height: window.innerHeight };
  const spot = placed(anchor.getBoundingClientRect(), { width: box.offsetWidth, height: box.offsetHeight }, room, side);
  box.style.setProperty("--sel-free", `${spot.free}px`);
  Object.assign(box.style, { left: `${spot.left}px`, top: spot.up ? "auto" : `${spot.top}px`, bottom: spot.up ? `${spot.bottom}px` : "auto", transformOrigin: spot.origin });
}

export function toggleMenu(options) {
  for (let at = shown; at; at = at.under) if (at.anchor === options.anchor) return at.close(true);
  return openMenu(options);
}

export function openMenu({ anchor, label, groups: given, head = null, search = false, placeholder = "", side = "bottom", empty = "", keycap = "", numbers = false, first = 0, instant = false, keep = false, width = 0, className = "", title = label, left = null }) {
  while (shown && !shown.box.contains(anchor)) shown.close(false);
  const under = shown;
  let closed = false;
  let query = "";
  const groups = () => (typeof given === "function" ? given() : given);
  const menu = lister({ label, numbers, first, empty, owner: () => focused, pick, many: keep });
  const sheet = sheeted();
  if (!search || sheet) menu.list.tabIndex = -1;
  const input = search
    ? h("input.sel-input", {
        placeholder,
        "aria-label": label,
        role: "combobox",
        "aria-expanded": "true",
        "aria-controls": menu.list.id,
        "aria-autocomplete": "list",
        spellcheck: "false",
        oninput: () => {
          query = input.value;
          menu.paint(groups(), query, -1);
        },
      })
    : null;
  const field = input && h("div.sel-field", {}, input, keycap ? h("kbd.sel-key", { "aria-hidden": "true" }, keycap) : null);
  const box = h(`div.sel${sheet ? ".sheet" : ""}${instant ? ".now" : ""}${className ? `.${className}` : ""}`, { role: "dialog", "aria-label": label, onkeydown: key }, field, head && h("div.sel-head", {}, head), menu.list);
  const focused = input || menu.list;
  const drawer = sheet ? createSheet({ box, title, close: () => close(true) }) : null;
  if (drawer) box.prepend(drawer.bar);

  function arm(item) {
    item.armed = performance.now();
    menu.paint(groups(), query, menu.kept.rows.indexOf(item));
    if (!drawer) float();
    focused.focus({ preventScroll: true });
  }

  function pick(item) {
    if (item.sure && !item.armed) return arm(item);
    if (item.sure && performance.now() - item.armed < TWICE) return;
    if (!keep || item.leaves) {
      close(true);
      return item.run();
    }
    const at = menu.kept.rows.indexOf(item);
    item.run();
    if (shown?.box !== box) return;
    if (!anchor.isConnected) return close(false);
    menu.paint(groups(), query, at);
  }

  function key(event) {
    event.stopPropagation();
    const { kept } = menu;
    const plain = numbers && !event.metaKey && !event.ctrlKey && !event.altKey;
    const number = plain ? numbered(event.key, kept.all.length, query, first) : -1;
    if (number >= 0) {
      event.preventDefault();
      return pick(kept.all[number]);
    }
    if (plain && early(event.key, query, first)) return event.preventDefault();
    const next = steered(event.key, kept.at, kept.rows.length, search ? "search" : "menu");
    if (!next) return;
    event.preventDefault();
    if ("at" in next) menu.show(next.at, true);
    else if (next.close) close(true);
    else if (kept.rows[next.pick]) pick(kept.rows[next.pick]);
  }

  function outside(event) {
    if (drawer) return;
    for (let at = shown; at && at !== under; at = at.under) if (at.box.contains(event.target)) return;
    if (!anchor.contains(event.target)) close(false);
  }

  function close(back) {
    if (closed) return;
    closed = true;
    while (shown && shown.box !== box) shown.close(false);
    shown = under;
    box.remove();
    drawer?.remove();
    window.removeEventListener("pointerdown", outside, true);
    window.removeEventListener("resize", resized);
    window.removeEventListener("popstate", leave);
    anchor.setAttribute("aria-expanded", "false");
    if (back && anchor.isConnected) anchor.focus({ preventScroll: true });
    left?.();
  }

  function leave() {
    close(false);
  }

  function resized() {
    if (!drawer || !sheeted()) return leave();
    drawer.place();
    menu.cue();
  }

  function float() {
    box.style.width = "max-content";
    document.body.append(box);
    const bar = menu.list.offsetWidth - menu.list.clientWidth;
    box.style.width = `${widened(box.getBoundingClientRect().width + bar + (keep ? TICK : 0), { width: window.innerWidth }, width)}px`;
    put(box, anchor, side);
  }

  menu.paint(groups(), query, -1);
  if (drawer) drawer.open();
  else float();
  menu.show(menu.kept.at);
  menu.cue();
  anchor.setAttribute("aria-expanded", "true");
  window.addEventListener("pointerdown", outside, true);
  window.addEventListener("resize", resized);
  window.addEventListener("popstate", leave);
  (drawer ? menu.list : focused).focus({ preventScroll: true });
  shown = { anchor, box, close, under };
  return close;
}

export function attachMenu({ field, anchor = field, label, side = "top", fit = false, empty = "", className = "", onEscape = null }) {
  const menu = lister({ label, numbers: false, empty, owner: () => field, pick: (item) => item.run() });
  const box = h(`div.sel.now.passive${className ? `.${className}` : ""}`, { role: "presentation", onpointerdown: (event) => event.preventDefault() }, menu.list);
  field.setAttribute("aria-controls", menu.list.id);
  field.setAttribute("aria-autocomplete", "list");
  field.setAttribute("aria-expanded", "false");

  function hide() {
    if (!box.isConnected) return;
    box.remove();
    window.removeEventListener("resize", place);
    field.setAttribute("aria-expanded", "false");
    field.removeAttribute("aria-activedescendant");
  }

  function place() {
    if (fit) box.style.width = `${anchor.getBoundingClientRect().width}px`;
    put(box, anchor, side);
    menu.cue();
  }

  function show(groups, at = -1) {
    menu.paint(groups, "", at);
    if (!box.isConnected) {
      document.body.append(box);
      window.addEventListener("resize", place);
    }
    field.setAttribute("aria-expanded", "true");
    place();
    menu.show(menu.kept.at);
  }

  function key(event) {
    if (!box.isConnected) return false;
    const { kept } = menu;
    const next = steered(event.key, kept.at, kept.rows.length, "field");
    if (!next) return false;
    event.preventDefault();
    if ("at" in next) menu.show(next.at, true);
    else if (next.close) (onEscape || hide)();
    else kept.rows[next.pick].run();
    return true;
  }

  return { show, hide, key, open: () => box.isConnected, at: () => menu.kept.at };
}
