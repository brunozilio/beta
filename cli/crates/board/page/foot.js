import { LANGUAGES, KEPT, translated } from "/own/language.js";
import { h, icon } from "./dom.js";
import { language, t } from "./words.js";

let shown = null;

function close(anchor) {
  shown?.remove();
  shown = null;
  document.removeEventListener("mousedown", outside);
  anchor?.focus();
}

function outside(event) {
  if (!shown?.contains(event.target)) close();
}

function rowOf(code, pick) {
  const on = code === language();
  return h(
    "button.menu-row.foot-row",
    { role: "menuitemradio", "aria-checked": String(on), onclick: () => pick(code) },
    h("span", {}, h("span.name", { lang: code }, LANGUAGES[code]), h("span.desc", {}, translated(code, language()))),
    on ? icon("check", "tick") : null,
  );
}

export function openFoot(anchor, changed) {
  if (shown) return close(anchor);
  const pick = (code) => {
    const other = code !== language();
    close();
    if (!other) return;
    localStorage.setItem(KEPT, code);
    changed();
  };
  const rows = Object.keys(LANGUAGES).map((code) => rowOf(code, pick));
  shown = h(
    "div.foot-menu",
    {
      role: "menu",
      "aria-label": t("Your account"),
      onkeydown: (event) => {
        const all = [...shown.querySelectorAll(".foot-row")];
        const at = all.indexOf(document.activeElement);
        const to = { ArrowDown: (at + 1) % all.length, ArrowUp: (at - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[event.key];
        if (event.key === "Escape") close(anchor);
        else if (to !== undefined) all[to].focus();
        else return;
        event.preventDefault();
        event.stopPropagation();
      },
    },
    h("a.menu-row.foot-row", { role: "menuitem", href: "/own/account" }, t("Your account")),
    h("div.pop-head", {}, t("Language")),
    rows,
  );
  const box = anchor.parentElement.getBoundingClientRect();
  Object.assign(shown.style, { left: `${box.left + 8}px`, bottom: `${window.innerHeight - box.top + 4}px` });
  document.body.append(shown);
  document.addEventListener("mousedown", outside);
  (shown.querySelector('[aria-checked="true"]') ?? shown.querySelector(".foot-row")).focus();
}
