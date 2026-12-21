import { h } from "./dom.js";

export const STEP = 16;
export const LEAP = 64;
export const TAP = 3;

const root = () => document.documentElement;
const keyOf = (name) => `board.size.${name}`;

export function clamp(width, min, max) {
  return Math.round(Math.min(Math.max(width, min), Math.max(min, max)));
}

export function dragged({ from, moved, invert = false, min, max, collapsible = false }) {
  const raw = from + moved * (invert ? -1 : 1);
  if (collapsible && raw < min / 2) return { width: min, shut: true };
  return { width: clamp(raw, min, max), shut: false };
}

export function stepped({ key, shift = false, width, invert = false, min, max, shut = false, collapsible = false }) {
  if (key === "Home") return { width: min, shut: false };
  if (key === "End") return { width: clamp(max, min, max), shut: false };
  if (key === "Enter" && collapsible) return { width, shut: !shut };
  if (key !== "ArrowLeft" && key !== "ArrowRight") return null;
  const way = (key === "ArrowRight" ? 1 : -1) * (invert ? -1 : 1);
  if (shut) return way > 0 ? { width: min, shut: false } : null;
  return { width: clamp(width + way * (shift ? LEAP : STEP), min, max), shut: false };
}

export function tapped({ closed, far, opens }) {
  return Boolean(closed && opens && far < TAP);
}

export function kept(name, store = localStorage) {
  const width = Number(store.getItem(keyOf(name)));
  return width > 0 ? width : 0;
}

export function restore(name) {
  const width = kept(name);
  if (width) root().style.setProperty(`--${name}`, `${width}px`);
}

export function folding(name, panel, store = localStorage) {
  const key = `board.shut.${name}`;
  let shut = store.getItem(key) === "1";

  function paint() {
    const element = panel();
    if (!element) return;
    element.classList.toggle("shut", shut);
    element.inert = shut;
  }

  function onShut(value) {
    shut = Boolean(value);
    if (shut) store.setItem(key, "1");
    else store.removeItem(key);
    paint();
  }

  return { shut: () => shut, onShut, paint };
}

export function sash({ name, label, measure, bounds, invert = false, shut = () => false, onShut = null }) {
  const named = () => (typeof name === "function" ? name() : name);
  const collapsible = typeof onShut === "function";
  const element = h("div.sash", { role: "separator", tabindex: "0", "aria-orientation": "vertical", "aria-label": label });

  function width() {
    return parseFloat(root().style.getPropertyValue(`--${named()}`)) || measure();
  }

  function limits() {
    const { min, max } = bounds();
    return { min, max: Math.max(min, max) };
  }

  function mark(width) {
    const { min, max } = limits();
    element.setAttribute("aria-valuemin", String(collapsible ? 0 : Math.round(min)));
    element.setAttribute("aria-valuemax", String(Math.round(max)));
    element.setAttribute("aria-valuenow", String(shut() ? 0 : Math.round(width)));
  }

  function set(width, keep) {
    const name = named();
    root().style.setProperty(`--${name}`, `${width}px`);
    if (keep) localStorage.setItem(keyOf(name), String(width));
    mark(width);
    window.dispatchEvent(new Event("resize"));
  }

  function close(value) {
    if (collapsible && value !== shut()) onShut(value);
  }

  function hint() {
    mark(width());
    const tip = collapsible && shut() ? element.dataset.show : "";
    if (tip) element.dataset.tip = tip;
    else delete element.dataset.tip;
  }

  element.addEventListener("pointerover", hint);
  element.addEventListener("focus", hint);

  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const start = event.clientX;
    const closed = shut();
    const from = closed ? 0 : width();
    const { min, max } = limits();
    let last = { width: from || min, shut: closed };
    let far = 0;
    element.setPointerCapture(event.pointerId);
    element.classList.add("dragging");
    document.body.classList.add("resizing");
    const move = (moved) => {
      if (moved.pointerId !== event.pointerId) return;
      far = Math.max(far, Math.abs(moved.clientX - start));
      last = dragged({ from, moved: moved.clientX - start, invert, min, max, collapsible });
      close(last.shut);
      if (!last.shut) set(last.width, false);
    };
    const end = (ended) => {
      if (ended.pointerId !== event.pointerId) return;
      if (element.hasPointerCapture?.(ended.pointerId)) element.releasePointerCapture(ended.pointerId);
      element.classList.remove("dragging");
      document.body.classList.remove("resizing");
      element.removeEventListener("pointermove", move);
      element.removeEventListener("pointerup", end);
      element.removeEventListener("pointercancel", end);
      element.removeEventListener("lostpointercapture", end);
      if (tapped({ closed, far, opens: element.dataset.show })) close(false);
      else if (!last.shut) set(last.width, true);
      hint();
    };
    element.addEventListener("pointermove", move);
    element.addEventListener("pointerup", end);
    element.addEventListener("pointercancel", end);
    element.addEventListener("lostpointercapture", end);
  });

  element.addEventListener("dblclick", () => {
    const name = named();
    localStorage.removeItem(keyOf(name));
    root().style.removeProperty(`--${name}`);
    close(false);
    mark(measure());
    window.dispatchEvent(new Event("resize"));
  });

  element.addEventListener("keydown", (event) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const { min, max } = limits();
    const next = stepped({ key: event.key, shift: event.shiftKey, width: width(), invert, min, max, shut: shut(), collapsible });
    if (!next) return;
    event.preventDefault();
    close(next.shut);
    if (!next.shut) set(next.width, true);
    hint();
  });

  return element;
}
