import { h, icon, replace } from "./dom.js";
import { card, goBack, open, render, state } from "./app.js";
import { docOf } from "./diffs.js";
import { beside, chosen, closed, focused, placed, swapped, tasked } from "./layout.js";
import { toggleMenu } from "./menu.js";
import { restore, sash } from "./sash.js";
import { neighbours, reachOf, stagesOf, toneOf } from "./stages.js";
import { stageHop } from "./stepper.js";
import { createTaskHead, headGroups } from "./taskhead.js";
import { taskActions } from "./taskmenu.js";
import { createTop, trail } from "./top.js";
import { otherOf, VIEWS, viewOf } from "./views.js";
import { t } from "./words.js";

export const NARROW = 900;
export const TIGHT = 560;
export const LEAST = 360;
const still = window.matchMedia("(prefers-reduced-motion: reduce)");

let last = null;

const now = () => tasked(state.view);
const keyOf = (pane) => (pane.id ? `${pane.look}:${pane.id}` : "choose");

export function asideKey(event) {
  if (event.type === "auxclick") return event.button === 1;
  return event.type === "click" && event.button === 0 && (event.metaKey || event.ctrlKey);
}

export function toggle() {
  const view = now();
  if (view.panes.length > 1) return open(closed(view, 1));
  const first = view.panes[0];
  const other = otherOf(first.look, first.id);
  open(other ? beside(view, other.id, first.id) : chosen(view));
}

export function openBeside(id, look = "activity") {
  if (state.view.name === "card") return open(beside(now(), look, id));
  if (last && card(last.panes[0].id) && last.panes[0].id !== id) return open(beside(last, look, id));
  open({ name: "card", panes: [{ look, id }] });
}

function taskOf(target) {
  const named = target.closest?.("[data-id]")?.dataset.id;
  return named && card(named) ? named : "";
}

export function watchAside(root) {
  const heard = (event) => {
    if (!asideKey(event)) return;
    const id = taskOf(event.target);
    if (!id) return;
    event.preventDefault();
    event.stopPropagation();
    openBeside(id, event.target.closest("[data-id]").dataset.look || "activity");
  };
  root.addEventListener("click", heard, true);
  root.addEventListener("auxclick", heard, true);
  root.addEventListener("mousedown", (event) => event.button === 1 && taskOf(event.target) && event.preventDefault(), true);
}

function sideButton(side, on, flip) {
  const label = on ? side.hide : side.show;
  return h(
    `button.icon-btn.pane-tool${on ? ".on" : ""}${side.edge === "end" ? ".end" : ""}`,
    { type: "button", "data-side-toggle": "", "aria-pressed": String(on), "aria-label": label, "data-tip": label, onclick: flip },
    icon("sidebar"),
  );
}

function chooser(body, at) {
  const button = h("button.btn.primary", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => choose() }, t("Choose a task"));
  body.append(h("div.pane-empty", {}, h("div.pane-empty-art", { "aria-hidden": "true" }, h("i"), h("i")), button));

  function choose() {
    const items = state.cards.map((each) => ({ label: each.title, note: each.key, run: () => open(placed(now(), at(), { look: "activity", id: each.id })) }));
    toggleMenu({ anchor: button, label: t("Open beside"), search: true, placeholder: t("Open beside…"), groups: [{ label: t("Tasks"), items }] });
  }

  requestAnimationFrame(() => button.isConnected && choose());
  return { update: () => {} };
}

function stepperOf(slot, entry) {
  const item = card(slot.pane.id);
  const stages = stagesOf(item);
  const index = stages.findIndex((stage) => stage.id === entry.stage);
  const reach = Math.max(reachOf(item), index);
  const onStep = (by) => {
    const doc = docOf(slot.pane.id);
    doc.stage = index + by;
    doc.landing = index + by;
    slot.handle.look("activity");
  };
  return stageHop({ stages, at: index, reach, tone: index === reachOf(item) ? toneOf(item, stages[index]) : "", onStep });
}

function createSlot(pane, place) {
  const element = h("section.view-pane", { tabindex: "-1", "data-pane": "" });
  const stepper = h("span.pane-step");
  const switcher = h("span.views", { role: "tablist", "aria-label": t("Task views") });
  const chrome = h("span.pane-tools");
  const top = createTop(open, { lead: [stepper, switcher], end: [chrome] });
  top.element.classList.add("pane-top");
  const body = h("div.pane-body");
  const head = createTaskHead({ onBack: goBack, groups: () => phoneGroups() });
  element.append(head.element, top.element, body);
  const entry = pane.id ? viewOf(pane.look) : null;
  const slot = { key: keyOf(pane), pane, element, at: 0, narrow: false, tight: false, over: "", sides: [] };
  const go = (next) => open(next);

  slot.handle = {
    active: () => now().panes.length < 2 || now().at === slot.at,
    speaks: () => {
      const view = now();
      const facing = view.panes[view.at];
      return slot.handle.active() || (facing.id === pane.id && !viewOf(facing.look)?.talks);
    },
    narrow: () => slot.narrow,
    stepper,
    show: (id) => go(placed(now(), slot.at, { look: pane.look, id })),
    look: (look) => go(placed(now(), slot.at, { look, id: pane.id })),
    stage: (stage) => {
      const wanted = VIEWS.find((each) => each.stage === stage && each.id !== pane.look && each.ready(pane.id));
      if (wanted) slot.handle.look(wanted.id);
      return Boolean(wanted);
    },
    sides: (list) => {
      slot.sides = list;
      paintSides();
      paintChrome();
    },
    menu: (groups) => {
      slot.menu = groups;
      paintChrome();
    },
    next: head.next,
    reveal: (edge) => {
      const side = slot.sides.find((each) => each.edge === edge);
      if (!side) return;
      if (slot.narrow) overlay(edge);
      else if (side.fold.shut()) side.fold.onShut(false);
    },
    settle: () => slot.over && overlay(""),
  };

  function overlay(edge) {
    slot.over = edge;
    paintSides();
    paintChrome();
  }

  function paintSides() {
    for (const side of slot.sides) {
      const over = slot.narrow && slot.over === side.edge;
      side.element.classList.toggle("over", over);
      side.element.classList.toggle(`over-${side.edge}`, over);
      if (slot.narrow) side.element.inert = !over;
      else side.fold.paint();
    }
  }

  function moreOf(split) {
    const label = split ? t("Pane options") : t("Task actions");
    const groups = () => [...(slot.menu?.() || []), ...(split ? [{ items: [{ label: t("Move to the other side"), icon: "split", run: () => go(swapped(now())) }, { label: t("Close pane"), icon: "x", run: () => go(closed(now(), slot.at)) }] }] : [])];
    if (!split && !slot.menu) return null;
    const more = h("button.icon-btn.pane-tool.pane-more", { type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": label, "data-tip": label }, icon("more"));
    more.addEventListener("click", () => toggleMenu({ anchor: more, label, groups: groups().filter((group) => group.items.length) }));
    return more;
  }

  function phoneGroups() {
    const view = now();
    const { prev, next } = neighbours(state.cards, pane.id);
    return headGroups({
      views: entry ? VIEWS.filter((each) => each.needs === entry.needs && each.ready(pane.id)) : [],
      look: pane.look,
      onLook: slot.handle.look,
      sides: slot.sides.filter((side) => !side.element.hidden),
      over: slot.over,
      onSide: (edge) => overlay(slot.over === edge ? "" : edge),
      prev,
      next,
      onShow: slot.handle.show,
      actions: slot.menu?.() || taskActions(pane.id),
      onClose: view.panes.length > 1 ? () => go(closed(view, slot.at)) : null,
    });
  }

  function paintChrome() {
    const split = now().panes.length > 1;
    const toggles = slot.narrow ? slot.sides.filter((side) => !side.element.hidden).map((side) => sideButton(side, slot.over === side.edge, () => overlay(slot.over === side.edge ? "" : side.edge))) : [];
    const shut = h("button.icon-btn.pane-tool", { type: "button", "aria-label": t("Close pane"), "data-tip": t("Close pane"), onclick: () => go(closed(now(), slot.at)) }, icon("x"));
    const splitter = h("button.icon-btn.pane-tool", { type: "button", "aria-label": t("Split"), "data-tip": t("Split"), "data-keys": "⌘ \\", onclick: toggle }, icon("split"));
    replace(chrome, toggles, moreOf(split), split ? shut : pane.id ? splitter : null);
  }

  function aside(entryTo) {
    const view = now();
    if (view.panes.length > 1) return go(placed(view, 1 - slot.at, { look: entryTo.id, id: pane.id }));
    go(beside(view, entryTo.id, pane.id));
  }

  function paintSwitch() {
    if (!entry) return replace(switcher);
    const tabs = VIEWS.filter((each) => each.needs === entry.needs).map((each) => {
      const ready = each.ready(pane.id);
      const on = each === entry;
      const pick = (event) => {
        if (!ready) return;
        if (asideKey(event) && !on) return (event.preventDefault(), aside(each));
        if (event.type === "click" && !on) slot.handle.look(each.id);
      };
      return h(
        `button.view-tab${on ? ".on" : ""}`,
        {
          type: "button",
          role: "tab",
          "aria-selected": String(on),
          "aria-disabled": ready ? null : "true",
          "aria-label": each.title(),
          "data-tip": ready ? (slot.tight ? each.title() : null) : t("No changes yet"),
          onclick: pick,
          onauxclick: pick,
          onmousedown: (event) => event.button === 1 && event.preventDefault(),
        },
        icon(each.glyph),
        h("span.view-name", {}, each.title()),
      );
    });
    replace(switcher, tabs);
  }

  function crumbs() {
    if (!pane.id) return [{ label: t("Side by side") }];
    const item = card(pane.id);
    const steps = trail({ name: "card", look: pane.look, id: pane.id }, { workspace: "", key: item?.key || "", title: item?.title || "" });
    return slot.at === 0 && !slot.narrow ? steps : [{ label: steps[1].label, key: steps[1].key }];
  }

  slot.mounted = entry ? entry.mount(body, pane.id, top.tools, slot.handle) : chooser(body, () => slot.at);

  const watch = new ResizeObserver(() => {
    const width = element.getBoundingClientRect().width;
    const narrow = width < NARROW;
    if (width < TIGHT !== slot.tight) {
      slot.tight = width < TIGHT;
      element.classList.toggle("tight", slot.tight);
      paintSwitch();
    }
    if (narrow === slot.narrow) return;
    slot.narrow = narrow;
    slot.over = "";
    element.classList.toggle("narrow", narrow);
    top.update(crumbs());
    paintSides();
    paintChrome();
  });
  watch.observe(element);

  const outside = (event) => {
    if (!slot.over) return;
    const side = slot.sides.find((each) => each.edge === slot.over);
    if (side?.element.contains(event.target) || event.target.closest?.("[data-side-toggle], .sel")) return;
    overlay("");
  };
  const escape = (event) => {
    if (event.key !== "Escape" || !slot.over || !slot.handle.active() || event.defaultPrevented) return;
    event.preventDefault();
    event.stopPropagation();
    overlay("");
  };
  document.addEventListener("pointerdown", outside, true);
  window.addEventListener("keydown", escape, true);

  slot.update = (at) => {
    slot.at = at;
    const split = now().panes.length > 1;
    element.classList.toggle("active", split && now().at === at);
    top.update(crumbs());
    const item = card(pane.id);
    head.update(item, item ? stagesOf(item)[reachOf(item)] : null);
    if (entry?.stage && item) replace(stepper, stepperOf(slot, entry));
    slot.mounted.update();
    paintSwitch();
    paintChrome();
  };
  slot.mark = () => element.classList.toggle("active", now().panes.length > 1 && now().at === slot.at);
  slot.destroy = () => {
    watch.disconnect();
    document.removeEventListener("pointerdown", outside, true);
    window.removeEventListener("keydown", escape, true);
    slot.mounted.destroy?.();
  };
  place(slot);
  return slot;
}

export function mountPanes(main) {
  main.classList.add("paned");
  restore("pane-w");
  const slots = new Map();
  let shown = [];
  const border = sash({
    name: "pane-w",
    label: t("Resize the panes"),
    measure: () => shown[0]?.element.getBoundingClientRect().width || 0,
    bounds: () => ({ min: LEAST, max: main.getBoundingClientRect().width - LEAST }),
  });
  border.classList.add("pane-sash");

  function take(slot) {
    const lean = (event) => {
      const view = now();
      if (view.panes.length < 2 || view.at === slot.at) return;
      state.view = focused(view, slot.at);
      for (const each of shown) each.mark();
      if (event.type === "pointerdown") window.addEventListener("pointerup", () => render(), { once: true });
      else render();
    };
    slot.element.addEventListener("pointerdown", lean, true);
    slot.element.addEventListener("focusin", lean);
  }

  function keys(event) {
    if (!(event.metaKey || event.ctrlKey)) return;
    if (!event.altKey && (event.key === "\\" || event.code === "Backslash")) {
      event.preventDefault();
      return toggle();
    }
    if (!event.altKey || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
    const view = now();
    if (view.panes.length < 2) return;
    event.preventDefault();
    event.stopPropagation();
    const at = event.key === "ArrowLeft" ? 0 : 1;
    state.view = focused(view, at);
    shown[at]?.element.focus({ preventScroll: true });
    render();
  }
  window.addEventListener("keydown", keys, true);

  function update() {
    const view = now();
    last = view;
    const wanted = view.panes.map(keyOf);
    for (const [key, slot] of slots)
      if (!wanted.includes(key)) {
        slot.destroy();
        slot.element.remove();
        slots.delete(key);
      }
    const next = view.panes.map((pane) => slots.get(keyOf(pane)) || createSlot(pane, (slot) => (slots.set(slot.key, slot), take(slot))));
    if (next.some((slot, at) => shown[at] !== slot) || next.length !== shown.length) {
      replace(main, next[0].element, next.length > 1 ? [border, next[1].element] : null);
      for (const slot of next) if (!shown.includes(slot) && shown.length && !still.matches) slot.element.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 150, easing: "cubic-bezier(0.25, 0.46, 0.45, 0.94)" });
    }
    shown = next;
    main.classList.toggle("split", next.length > 1);
    next.forEach((slot, at) => slot.update(at));
  }

  return {
    update,
    destroy: () => {
      window.removeEventListener("keydown", keys, true);
      for (const slot of slots.values()) slot.destroy();
      slots.clear();
      main.classList.remove("paned", "split");
    },
  };
}
