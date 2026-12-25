import { h, icon, replace } from "./dom.js";
import { api, attempt, card, goBack, mayOn, open, render, state } from "./app.js";
import { askedAside, taskHash } from "./address.js";
import { docOf } from "./diffs.js";
import { holdDock, roomOf } from "./dockroom.js";
import { toggleMenu } from "./menu.js";
import { createModes } from "./modes.js";
import { askedOnce } from "./opinion.js";
import { createReading } from "./reading.js";
import { createStageModels } from "./stagemodels.js";
import { createStages, leadsToReview } from "./stagenav.js";
import { slot } from "./slots.js";
import { reachOf, stagesOf, toneOf } from "./stages.js";
import { stageNow } from "./stepper.js";
import { createTaskHead, headGroups } from "./taskhead.js";
import { taskActions } from "./taskmenu.js";
import { choicesOf, chooseModels } from "./taskmodels.js";
import { createTop, trail } from "./top.js";
import { VIEWS, viewOf } from "./views.js";
import { t } from "./words.js";
import { adopted } from "./tasksync.js";

export const NARROW = 900;
const FADE = { duration: 120, easing: "cubic-bezier(0.25, 0.46, 0.45, 0.94)" };
const still = window.matchMedia("(prefers-reduced-motion: reduce)");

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

export function mountTask(main, { id }) {
  const stage = h("span.pane-stage");
  const toggles = h("span.pane-tools");
  const more = h("button.icon-btn.pane-tool", { type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": t("Task actions"), "data-tip": t("Task actions") }, icon("more"));
  more.addEventListener("click", () => toggleMenu({ anchor: more, label: t("Task actions"), head: factsOf(), groups: actions() }));
  const top = createTop(open, { lead: [stage], end: [toggles, more] });
  top.element.classList.add("pane-top");
  const doc = docOf(id);
  const reading = createReading(id, doc);
  const looking = () => viewOf(state.view.look).id;
  const drives = () => Boolean(mayOn(card(id)).drive);
  const models = createStageModels({ now: () => choicesOf(card(id)), may: drives, choose: (fields) => chooseModels(id, fields) });
  const modes = createModes({ card: () => card(id), may: drives, sandboxed: () => Boolean(state.allowed.sandboxed), send: (buildMode) => attempt(() => api("PATCH", `/api/cards/${id}`, { buildMode })) });
  const stages = createStages({ read: () => ({ card: card(id), doc, look: looking(), drive: drives() }), reading, onStage: toStage, onStep: toStep, onAgain: readAgain, models, modes });
  const body = h("div.pane-body", {}, stages.element, stages.sash);
  const head = createTaskHead({ onBack: goBack, groups: phoneGroups, facts: factsOf });
  const element = h("section.view-pane", {}, head.element, top.element, body);
  main.append(element);
  const mounted = new Map();
  let active = null;
  let narrow = false;
  let over = "";

  const sides = () => [stages.side, active?.side].filter(Boolean);
  const shownSides = () => sides().filter((side) => !side.element.hidden);
  const flip = (edge) => overlay(over === edge ? "" : edge);
  const actions = () => active?.menu?.() || taskActions(id);
  const ready = () => Boolean(card(id)) && leadsToReview(card(id), doc);

  function factsOf() {
    const item = card(id);
    return item ? slot("facts", { card: item }) : null;
  }

  function paneOf(held) {
    const mine = (run) => (...given) => (active === held ? run(...given) : undefined);
    return {
      reading,
      stages: stages.paint,
      ask: readAgain,
      look: (next) => lookAt(next),
      stage: (wanted) => wanted === "review" && ready() && lookAt("review"),
      side: (side) => (held.side = side),
      menu: (groups) => (held.menu = groups),
      next: mine(head.next),
      reveal: mine((edge) => {
        const side = sides().find((each) => each.edge === edge);
        if (!side || side.element.hidden) return;
        if (narrow) overlay(edge);
        else if (side.fold?.shut()) side.fold.onShut(false);
      }),
      sides: mine(() => {
        if (over && !shownSides().some((side) => side.edge === over)) overlay("");
        paintToggles();
      }),
      narrow: () => narrow,
      settle: mine(() => over && overlay("")),
    };
  }

  function mountView(entry) {
    const held = { id: entry.id, element: h("div.pane-view"), side: null, menu: null, view: null };
    mounted.set(entry.id, held);
    body.append(held.element);
    held.view = entry.mount(held.element, id, paneOf(held), top.tools);
    return held;
  }

  function turn(fade) {
    const entry = viewOf(state.view.look);
    if (active?.id === entry.id) return;
    const before = active;
    const held = before?.element.contains(document.activeElement);
    if (over) overlay("");
    before?.view.hide();
    if (before) before.element.hidden = true;
    active = mounted.get(entry.id) || mountView(entry);
    active.element.hidden = false;
    active.view.show();
    if (held) active.view.centre.focus({ preventScroll: true });
    if (fade && !still.matches) active.element.animate([{ opacity: 0 }, { opacity: 1 }], FADE);
    paintSides();
    beside.disconnect();
    beside.observe(active.view.centre);
    clearDock();
  }

  function lookAt(look, event) {
    if (look === looking()) return true;
    open({ name: "card", id, look });
    turn(event?.detail > 0);
    update();
    return true;
  }

  function toStage(stageId, event) {
    const review = stageId === "review" && ready();
    lookAt(review ? "review" : "activity", event);
    if (!review) active.view.goStage(stageId);
    overlay("");
  }

  function toStep({ item, ...place }, event) {
    lookAt(item ? "activity" : "review", event);
    if (item) active.view.pick(item);
    else active.view.go(place);
    overlay("");
  }

  async function readAgain(model) {
    const paint = () => (stages.paint(), render());
    const done = await askedOnce(doc, paint, () => attempt(() => api("POST", `/api/cards/${id}/opinion`, { model })));
    adopted(card(id), done);
    paint();
    return done;
  }

  function overlay(edge) {
    const left = over && over !== edge ? sides().find((side) => side.edge === over) : null;
    const held = left?.element.contains(document.activeElement);
    over = edge;
    paintSides();
    paintToggles();
    if (held) refocus(left.edge);
  }

  function refocus(edge) {
    const back = toggles.children[shownSides().findIndex((side) => side.edge === edge)];
    if (back?.offsetParent) back.focus({ preventScroll: true });
    else head.focus();
  }

  function paintSides() {
    for (const side of sides()) {
      const on = narrow && over === side.edge;
      side.element.classList.toggle("over", on);
      side.element.classList.toggle(`over-${side.edge}`, on);
      side.element.inert = narrow && !on;
      if (!narrow) side.fold?.paint();
    }
  }

  function phoneGroups() {
    const views = VIEWS.filter((each) => each.id !== active?.id && (each.id !== "review" || ready()));
    return headGroups({ views, onLook: (look) => lookAt(look), sides: shownSides(), over, onSide: flip, actions: actions() });
  }

  function paintToggles() {
    replace(toggles, narrow ? shownSides().map((side) => sideButton(side, over === side.edge, () => flip(side.edge))) : null);
  }

  function paintCrumbs() {
    const item = card(id);
    const steps = trail({ name: "card" }, { key: item?.key || "", title: item?.title || "" });
    top.update(narrow ? steps.slice(1) : steps);
  }

  function clearDock() {
    const room = active && !narrow ? roomOf(main.parentNode.getBoundingClientRect(), active.view.centre.getBoundingClientRect()) : null;
    if (room || narrow) holdDock(main.parentNode, room);
  }

  const beside = new ResizeObserver(clearDock);

  const watch = new ResizeObserver(() => {
    const width = element.getBoundingClientRect().width;
    if (width < NARROW === narrow) return;
    narrow = width < NARROW;
    element.classList.toggle("narrow", narrow);
    paintCrumbs();
    overlay("");
    active?.view.update();
    clearDock();
  });
  watch.observe(element);

  const outside = (event) => {
    if (!over) return;
    const side = sides().find((each) => each.edge === over);
    if (side?.element.contains(event.target) || event.target.closest?.("[data-side-toggle], .sel, .sheet-scrim")) return;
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
    turn(false);
    paintCrumbs();
    head.update(item, now);
    replace(stage, now && stageNow(now, toneOf(item, now)));
    active.view.update();
    stages.paint();
    paintToggles();
    more.hidden = !actions().length;
  }

  return {
    update,
    destroy: () => {
      watch.disconnect();
      beside.disconnect();
      holdDock(main.parentNode, null);
      document.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", escape, true);
      for (const { view } of mounted.values()) view.destroy();
    },
  };
}
