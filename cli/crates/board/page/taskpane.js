import { h, icon, replace } from "./dom.js";
import { card, goBack, open } from "./app.js";
import { askedAside, taskHash } from "./address.js";
import { toggleMenu } from "./menu.js";
import { reachOf, stagesOf, toneOf } from "./stages.js";
import { stageNow } from "./stepper.js";
import { createTaskHead, headGroups } from "./taskhead.js";
import { taskActions } from "./taskmenu.js";
import { createTop, trail } from "./top.js";
import { VIEWS, viewOf } from "./views.js";
import { t } from "./words.js";

export const NARROW = 900;
export const TIGHT = 560;

export function watchNewTab(root) {
  const taskOf = (target) => (target.closest?.("a[href]") ? null : target.closest?.("[data-id]"));
  const heard = (event) => {
    const { id, look } = (askedAside(event) && taskOf(event.target)?.dataset) || {};
    if (!id || !card(id)) return;
    event.preventDefault();
    event.stopPropagation();
    window.open(taskHash({ id, look }, VIEWS), "_blank");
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

export function mountTask(main, { id, look }) {
  const entry = viewOf(look);
  const stage = h("span.pane-stage");
  const toggles = h("span.pane-tools");
  const switcher = h("span.views", { role: "tablist", "aria-label": t("Task views") });
  const more = h("button.icon-btn.pane-tool", { type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": t("Task actions"), "data-tip": t("Task actions") }, icon("more"));
  more.addEventListener("click", () => toggleMenu({ anchor: more, label: t("Task actions"), groups: actions() }));
  const top = createTop(open, { lead: [stage], end: [toggles, switcher, more] });
  top.element.classList.add("pane-top");
  const body = h("div.pane-body");
  const head = createTaskHead({ onBack: goBack, groups: phoneGroups });
  const element = h("section.view-pane", {}, head.element, top.element, body);
  main.append(element);
  let narrow = false;
  let tight = false;
  let over = "";
  let sides = [];
  let menu = null;

  const show = (next) => open({ name: "card", id: next, look: entry.id });
  const lookAt = (next) => open({ name: "card", id, look: next });
  const shownSides = () => sides.filter((side) => !side.element.hidden);
  const flip = (edge) => overlay(over === edge ? "" : edge);
  const actions = () => menu?.() || taskActions(id);

  const pane = {
    show,
    look: lookAt,
    stage: (wanted) => {
      const view = VIEWS.find((each) => each.stage === wanted && each !== entry && each.ready(id));
      if (view) lookAt(view.id);
      return Boolean(view);
    },
    sides: (list) => {
      sides = list;
      paintSides();
      paintToggles();
    },
    menu: (groups) => (menu = groups),
    next: head.next,
    reveal: (edge) => {
      const side = sides.find((each) => each.edge === edge);
      if (!side) return;
      if (narrow) overlay(edge);
      else if (side.fold.shut()) side.fold.onShut(false);
    },
    settle: () => over && overlay(""),
  };

  function overlay(edge) {
    over = edge;
    paintSides();
    paintToggles();
  }

  function paintSides() {
    for (const side of sides) {
      const on = narrow && over === side.edge;
      side.element.classList.toggle("over", on);
      side.element.classList.toggle(`over-${side.edge}`, on);
      if (narrow) side.element.inert = !on;
      else side.fold.paint();
    }
  }

  function phoneGroups() {
    return headGroups({ views: VIEWS.filter((each) => each.ready(id)), look: entry.id, onLook: lookAt, sides: shownSides(), over, onSide: flip, actions: actions() });
  }

  function paintToggles() {
    replace(toggles, narrow ? shownSides().map((side) => sideButton(side, over === side.edge, () => flip(side.edge))) : null);
  }

  function tab(each) {
    const ready = each.ready(id);
    const on = each === entry;
    return h(
      `button.view-tab${on ? ".on" : ""}`,
      {
        type: "button",
        role: "tab",
        "aria-selected": String(on),
        "aria-disabled": ready ? null : "true",
        "aria-label": each.title(),
        "data-tip": ready ? (tight ? each.title() : null) : t("No changes yet"),
        onclick: () => ready && !on && lookAt(each.id),
      },
      icon(each.glyph),
      h("span.view-name", {}, each.title()),
    );
  }

  const paintSwitch = () => replace(switcher, VIEWS.map(tab));

  function paintCrumbs() {
    const item = card(id);
    const steps = trail({ name: "card" }, { key: item?.key || "", title: item?.title || "" });
    top.update(narrow ? steps.slice(1) : steps);
  }

  const mounted = entry.mount(body, id, pane, top.tools);

  const watch = new ResizeObserver(() => {
    const width = element.getBoundingClientRect().width;
    if (width < TIGHT !== tight) {
      tight = width < TIGHT;
      element.classList.toggle("tight", tight);
      paintSwitch();
    }
    if (width < NARROW === narrow) return;
    narrow = width < NARROW;
    element.classList.toggle("narrow", narrow);
    paintCrumbs();
    overlay("");
  });
  watch.observe(element);

  const outside = (event) => {
    if (!over) return;
    const side = sides.find((each) => each.edge === over);
    if (side?.element.contains(event.target) || event.target.closest?.("[data-side-toggle], .sel")) return;
    overlay("");
  };
  const escape = (event) => {
    if (event.key !== "Escape" || !over || event.defaultPrevented) return;
    event.preventDefault();
    event.stopPropagation();
    overlay("");
  };
  document.addEventListener("pointerdown", outside, true);
  window.addEventListener("keydown", escape, true);

  function update() {
    const item = card(id);
    const now = item ? stagesOf(item)[reachOf(item)] : null;
    paintCrumbs();
    head.update(item, now);
    replace(stage, now && stageNow(now, toneOf(item, now)));
    mounted.update();
    paintSwitch();
    paintToggles();
    more.hidden = !actions().length;
  }

  return {
    update,
    destroy: () => {
      watch.disconnect();
      document.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", escape, true);
      mounted.destroy();
    },
  };
}
