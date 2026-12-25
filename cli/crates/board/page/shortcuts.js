import { h, icon, replace } from "./dom.js";
import { MOD } from "./modkey.js";
import { t } from "./words.js";

const PARTS = () => [
  [t("Anywhere"), [[`${MOD} K`, t("Search and commands")], ["C", t("New task")], ["G I", t("Inbox")], ["G B", t("Board")], ["G D", t("Dashboard")], ["G M", t("Maintenance")], ["G S", t("Squads")], ["G ,", t("Settings")], ["[", t("Toggle sidebar")], ["?", t("Keyboard shortcuts")]]],
  [t("Board"), [["P", t("Priority")], ["M", t("Task actions")]]],
  [t("Task"), [["⇧ →", t("Next task")], ["⇧ ←", t("Previous task")], ["R", t("Open the review")], ["Y", t("Accept")], ["N", t("Dismiss")], ["Esc Esc", t("Stop agent")]]],
  [t("Inbox"), [["J", t("Next task")], ["K", t("Previous task")], ["↵", t("Open task")]]],
];

let shown = null;

export function openShortcuts() {
  if (shown) return shown();
  const before = document.activeElement;
  const shut = h("button.icon-btn", { type: "button", "aria-label": t("Close"), onclick: () => close() }, icon("x"));
  const part = ([name, rows]) => h("section", {}, h("h3", {}, name), h("dl", {}, rows.map(([keys, does]) => h("div", {}, h("dt", {}, does), h("dd", {}, keys.split(" ").map((each) => h("kbd", {}, each)))))));
  const box = h("div.keys-box", { role: "dialog", "aria-modal": "true", "aria-label": t("Keyboard shortcuts"), tabindex: "-1" }, h("header", {}, h("h2", {}, t("Keyboard shortcuts")), shut), h("div.keys-parts", {}, PARTS().map(part)));
  const back = h("div.command-back.keys-back", { onpointerdown: (event) => event.target === back && close(), onkeydown: heard }, box);

  function heard(event) {
    event.stopPropagation();
    if (event.key === "Escape" || event.key === "?") return event.preventDefault(), close();
    if (event.key === "Tab") return event.preventDefault(), shut.focus();
  }

  function close() {
    if (shown !== close) return;
    shown = null;
    window.removeEventListener("popstate", close);
    replace(back);
    back.remove();
    if (before?.isConnected) before.focus({ preventScroll: true });
  }

  shown = close;
  window.addEventListener("popstate", close);
  document.body.append(back);
  box.focus({ preventScroll: true });
}
