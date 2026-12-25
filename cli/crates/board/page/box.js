import { h, icon, replace } from "./dom.js";
import { t } from "./words.js";

const STOPS = "a[href], button:not(:disabled), input:not(:disabled), textarea, summary";

export function dialogBox(label, close) {
  const box = h("div.dlg", { role: "dialog", "aria-modal": "true", "aria-label": label, tabindex: "-1" });
  const element = h("div.dlg-back", { onpointerdown: (event) => event.target === element && close() }, box);
  const before = document.activeElement;

  box.addEventListener("keydown", (event) => {
    if (event.key !== "Tab") return;
    const stops = [...box.querySelectorAll(STOPS)];
    if (!stops.length) return;
    const [first, last] = [stops[0], stops[stops.length - 1]];
    const [from, to] = event.shiftKey ? [first, last] : [last, first];
    if (document.activeElement !== from) return;
    event.preventDefault();
    to.focus();
  });

  return {
    box,
    element,
    close: () => {
      element.remove();
      if (before?.isConnected) before.focus({ preventScroll: true });
    },
  };
}

export function openBox(title, left = () => {}) {
  const body = h("div.dlg-body");
  const shell = dialogBox(title, close);

  function close() {
    if (!shell.element.isConnected) return;
    shell.close();
    left();
  }

  replace(shell.box, h("header.dlg-head", {}, h("h2", {}, title), h("button.icon-btn", { type: "button", "aria-label": t("Close"), "data-tip": t("Close"), "data-keys": t("Esc"), onclick: close }, icon("x"))), body);
  shell.box.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    event.stopPropagation();
    close();
  });
  document.body.append(shell.element);
  return {
    close,
    show: (...inside) => {
      replace(body, inside);
      (body.querySelector("input") || shell.box).focus({ preventScroll: true });
    },
  };
}
