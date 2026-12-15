import { h } from "./dom.js";

const root = document.documentElement;

export function restore(name) {
  const kept = Number(localStorage.getItem(`board.size.${name}`));
  if (kept > 0) root.style.setProperty(`--${name}`, `${kept}px`);
}

export function sash({ name, label, measure, bounds, invert = false }) {
  const element = h("div.sash", { role: "separator", tabindex: "0", "aria-orientation": "vertical", "aria-label": label });

  function set(width, keep) {
    const { min, max } = bounds();
    const clamped = Math.round(Math.min(max, Math.max(min, width)));
    root.style.setProperty(`--${name}`, `${clamped}px`);
    element.setAttribute("aria-valuenow", String(clamped));
    if (keep) localStorage.setItem(`board.size.${name}`, String(clamped));
    window.dispatchEvent(new Event("resize"));
  }

  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const start = event.clientX;
    const width = measure();
    element.setPointerCapture(event.pointerId);
    element.classList.add("dragging");
    document.body.classList.add("resizing");
    const move = (moved) => set(width + (moved.clientX - start) * (invert ? -1 : 1), false);
    const end = (ended) => {
      element.releasePointerCapture(ended.pointerId);
      element.classList.remove("dragging");
      document.body.classList.remove("resizing");
      element.removeEventListener("pointermove", move);
      element.removeEventListener("pointerup", end);
      element.removeEventListener("pointercancel", end);
      set(measure(), true);
    };
    element.addEventListener("pointermove", move);
    element.addEventListener("pointerup", end);
    element.addEventListener("pointercancel", end);
  });

  element.addEventListener("dblclick", () => {
    localStorage.removeItem(`board.size.${name}`);
    root.style.removeProperty(`--${name}`);
    window.dispatchEvent(new Event("resize"));
  });

  element.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const step = (event.shiftKey ? 40 : 10) * (event.key === "ArrowRight" ? 1 : -1) * (invert ? -1 : 1);
    set(measure() + step, true);
  });

  return element;
}
