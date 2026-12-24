import { h, icon } from "./dom.js";
import { typing } from "./rail.js";
import { t } from "./words.js";

const LEAVING = ["popstate", "board-mount"];

export function openBox({ label, move = null, gone = () => null, again = () => null, lettered = null }) {
  const before = document.activeElement;
  const panel = h("div.rv-box-panel");
  const bar = h("div.rv-box-bar");
  const close = h("button.icon-btn.rv-box-close", { type: "button", "aria-label": t("Close"), "data-tip": t("Close"), "data-keys": "Esc", onclick: () => shut() }, icon("x"));
  const box = h("div.rv-box", { role: "dialog", "aria-modal": "true", "aria-label": label }, close, panel, bar);
  box.addEventListener("pointerdown", (event) => event.target === box && shut());

  function key(event) {
    if (event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
    if ((event.target?.closest?.("[aria-modal]") || box) !== box) return;
    const moves = { ArrowLeft: -1, ArrowRight: 1 };
    if (moves[event.key] && document.activeElement?.tagName === "VIDEO") return;
    if (event.key === "Escape") shut();
    else if (move && moves[event.key]) move(moves[event.key]);
    else if (event.key === "Tab") {
      const stops = [...box.querySelectorAll("button, video")].filter((each) => !each.disabled && !each.closest("[hidden]"));
      const edge = event.shiftKey ? stops[0] : stops[stops.length - 1];
      if (document.activeElement !== edge && box.contains(document.activeElement)) return;
      stops[event.shiftKey ? stops.length - 1 : 0].focus();
    } else if (!lettered) return;
    else if (!lettered(event.key.toLowerCase())) return event.stopPropagation();
    event.preventDefault();
    event.stopPropagation();
  }

  function shut() {
    window.removeEventListener("keydown", key, { capture: true });
    for (const name of LEAVING) window.removeEventListener(name, shut);
    box.remove();
    gone();
    (before?.isConnected ? before : again())?.focus({ preventScroll: true });
  }

  function show() {
    window.addEventListener("keydown", key, { capture: true });
    for (const name of LEAVING) window.addEventListener(name, shut);
    document.body.append(box);
    close.focus();
  }

  return { panel, bar, show, shut };
}
