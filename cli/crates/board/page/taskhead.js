import { h, icon, replace } from "./dom.js";
import { toggleMenu } from "./menu.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const item = (label, icon, run, rest = {}) => ({ label, icon, run, ...rest });

export function headGroups({ views, look, onLook, sides, over, onSide, prev, next, onShow, actions, onClose }) {
  const shown = views.map((view) => item(view.title(), view.glyph, () => view.id !== look && onLook(view.id), { on: view.id === look }));
  const panels = sides.map((side) => item(over === side.edge ? side.hide : side.show, icon("sidebar", side.edge === "end" ? "flipped" : ""), () => onSide(side.edge), side.count ? { side: side.count() } : {}));
  const hops = [
    prev && item(t("Previous task"), "up", () => onShow(prev.id), { note: prev.title }),
    next && item(t("Next task"), "down", () => onShow(next.id), { note: next.title }),
  ].filter(Boolean);
  const close = onClose ? [item(t("Close pane"), "x", onClose)] : [];
  return [{ items: shown }, { items: panels }, { items: hops }, ...actions, { items: close }].filter((group) => group.items.length);
}

export function createTaskHead({ onBack, groups }) {
  let run = null;
  let stage = null;
  let key = "";
  let named = null;
  const back = h("button.icon-btn.task-back", { type: "button", "aria-label": t("Back"), onclick: () => onBack() }, icon("left"));
  const name = h("span");
  const title = h("button.task-name", { type: "button", "aria-expanded": "false", onclick: () => unfold(title.getAttribute("aria-expanded") !== "true") }, name);
  const step = h("button.btn.primary.task-next", { type: "button", hidden: true, onclick: () => run?.() });
  const more = h("button.icon-btn.task-more", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": t("Task actions"), onclick: () => menu() }, icon("more"));
  const element = h("header.task-head", {}, back, h("h1.task-title", {}, title), step, more);

  function unfold(on) {
    title.setAttribute("aria-expanded", String(on));
  }

  function menu() {
    const head = stage ? [stageMark(stage.id), h("span.side-who", {}, h("b", {}, key || stage.name), key ? h("small", {}, stage.name) : null)] : null;
    toggleMenu({ anchor: more, label: t("Task actions"), side: "bottom-end", head, groups: groups() });
  }

  function update(card, at) {
    stage = at;
    key = card?.key || "";
    const text = card?.title || t("Side by side");
    if (text === named) return;
    named = text;
    name.textContent = text;
    unfold(false);
  }

  function next(wanted) {
    run = wanted?.run || null;
    const label = wanted?.label || "";
    if (step.textContent !== label) replace(step, label);
    if (!label && document.activeElement === step) more.focus({ preventScroll: true });
    step.hidden = !label;
  }

  return { element, update, next };
}
