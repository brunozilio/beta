import { h } from "./dom.js";
import { t } from "./words.js";

export function createNetwork({ again, back, quiet }) {
  let line = null;
  let trying = false;

  async function retry() {
    if (trying) return;
    trying = true;
    line?.querySelector("button").setAttribute("aria-busy", "true");
    await again();
    trying = false;
    line?.querySelector("button").removeAttribute("aria-busy");
  }

  function lost() {
    if (line || quiet()) return;
    line = h("div.lock-line.net-line", {}, h("p", { role: "status" }, h("strong", {}, t("No connection.")), " ", t("What you see may be out of date.")), h("div.lock-acts", {}, h("button.btn", { type: "button", onclick: retry }, t("Try now"))));
    document.body.prepend(line);
    document.documentElement.classList.add("has-line");
  }

  function found() {
    if (!line) return;
    line.remove();
    line = null;
    if (!document.querySelector(".lock-line")) document.documentElement.classList.remove("has-line");
    back();
  }

  window.addEventListener("offline", lost);
  window.addEventListener("online", retry);
  return { lost, found, down: () => Boolean(line) };
}

export const SILENCE = 50000;

export function createHearing({ lost, clock = Date.now }) {
  let heard = clock();
  const hears = () => (heard = clock());

  function check() {
    if (clock() - heard <= SILENCE) return;
    hears();
    lost();
  }

  return { hears, check };
}
