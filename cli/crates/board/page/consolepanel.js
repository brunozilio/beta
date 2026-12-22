import { h, icon, replace } from "./dom.js";
import { api, attempt, render, state } from "./app.js";
import { createKept, place } from "./kept.js";
import { createPressing } from "./pressing.js";
import { timeline } from "./timeline.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { t } from "./words.js";

const expanded = new Set();
let panel = null;
let stick = true;
let inner = null;
let pressing = null;
let kept = null;

function answer(item, body) {
  attempt(() => api("POST", "/api/console/dialog", { asked: item.asked, ...body }));
}

export function openConsole() {
  state.consoleOpen = true;
  stick = true;
  render();
}

function hide() {
  state.consoleOpen = false;
  render();
}

function onKey(event) {
  if (!state.consoleOpen) return;
  const dialog = pendingDialog(state.console);
  if (dialog && pickByKey(event)) return;
  if (event.key !== "Escape") return;
  if (dialog) {
    event.preventDefault();
    return closeDialog(dialog, (body) => answer(dialog, body));
  }
  if (event.target.closest?.("textarea, input")) return;
  event.preventDefault();
  hide();
}
document.addEventListener("keydown", onKey);

export function consolePanel() {
  const card = state.console;
  if (!state.consoleOpen || !card) {
    pressing?.stop();
    panel = inner = pressing = null;
    return null;
  }
  if (panel && pressing.waits()) return panel;
  if (!inner) {
    inner = h("div.timeline-inner");
    pressing = createPressing(inner, { repaint: render });
    kept = createKept();
  }
  const ctx = {
    plain: true,
    root: state.workspace,
    expanded,
    kept,
    toggle: (id) => {
      expanded.has(id) ? expanded.delete(id) : expanded.add(id);
      render();
    },
  };
  const nodes = timeline(card, ctx);
  const running = card.state === "running" || card.state === "waiting";
  const scroller = panel?.querySelector(".console-scroll") || h("div.console-scroll");
  scroller.onscroll = () => (stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 60);
  place(inner, nodes, pressing.holding());
  if (inner.parentNode !== scroller) replace(scroller, inner);
  const dialog = pendingDialog(card);
  const fresh =
    panel ||
    h("section.console-panel", { role: "dialog" });
  fresh.setAttribute("aria-label", t("Console"));
  replace(
    fresh,
    h(
      "div.console-head",
      {},
      icon("slash"),
      h("span.console-title", {}, t("Console")),
      running ? h("span.console-busy", {}, h("span.working-mark", {}, h("i"), h("i"), h("i"))) : null,
      h("span.grow"),
      running ? h("button.icon-btn", { "data-tip": t("Stop"), "aria-label": t("Stop the command"), onclick: () => attempt(() => api("POST", "/api/console/stop")) }, icon("stop")) : null,
      h("button.icon-btn", { "data-tip": t("Clear"), "aria-label": t("Clear the console"), onclick: () => attempt(() => api("DELETE", "/api/console")) }, icon("trash")),
      h("button.icon-btn", { "data-tip": t("Close"), "aria-label": t("Close the console"), onclick: hide }, icon("x")),
    ),
    scroller,
    dialog ? h("div.console-dock", {}, dialogCard(dialog, (body) => answer(dialog, body))) : null,
  );
  panel = fresh;
  requestAnimationFrame(() => stick && (scroller.scrollTop = scroller.scrollHeight));
  return fresh;
}
