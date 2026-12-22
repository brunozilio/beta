import { h } from "./dom.js";
import { t } from "./words.js";

const KEPT = "board.mode";
const ASK = "default";
const EDIT = "accept_edits";
const FREE = "bypass";
const MODES = [
  [ASK, () => t("Ask|mode")],
  [EDIT, () => t("Edit")],
  [FREE, () => t("Free|mode")],
];

export const lastMode = (store = localStorage) => store.getItem(KEPT) || "";

export function modeOf(card, sandboxed) {
  if (card.buildMode === FREE && !sandboxed) return EDIT;
  if (card.buildMode) return card.buildMode;
  const built = card.planState === "accepted" || (card.items || []).some((item) => item.kind === "verdict" && item.approved);
  return ["review", "done"].includes(card.column) && !built ? ASK : EDIT;
}

export function createModes({ card, may, sandboxed, send, store = localStorage }) {
  const buttons = MODES.map(([mode, name], at) => h("button.mode", { type: "button", role: "radio", "data-side": "top", onclick: () => choose(mode), onkeydown: (event) => step(event, at) }, name()));
  const element = h("div.modes", { role: "radiogroup", "aria-label": t("Mode") }, buttons);
  const barred = (mode) => !may() || (mode === FREE && !sandboxed());

  async function choose(mode) {
    const held = card();
    if (!held || barred(mode) || modeOf(held, sandboxed()) === mode) return;
    const before = held.buildMode;
    held.buildMode = mode;
    paint();
    if (await send(mode)) return store.setItem(KEPT, mode);
    const now = card();
    if (now?.buildMode === mode) now.buildMode = before;
    paint();
  }

  function step(event, at) {
    const way = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!way) return;
    event.preventDefault();
    event.stopPropagation();
    const open = MODES.map(([mode], index) => index).filter((index) => !barred(MODES[index][0]));
    if (!open.length) return;
    const next = open[(open.indexOf(at) + way + open.length) % open.length];
    buttons[next].focus({ preventScroll: true });
    choose(MODES[next][0]);
  }

  function paint() {
    const held = card();
    if (!held) return;
    const now = modeOf(held, sandboxed());
    MODES.forEach(([mode], at) => {
      const button = buttons[at];
      const why = may() && mode === FREE && !sandboxed() ? t("Needs the sandbox") : "";
      button.classList.toggle("on", mode === now);
      button.setAttribute("aria-checked", String(mode === now));
      button.setAttribute("tabindex", mode === now ? "0" : "-1");
      for (const [name, value] of [["aria-disabled", barred(mode) ? "true" : ""], ["aria-description", why], ["data-tip", why]]) value ? button.setAttribute(name, value) : button.removeAttribute(name);
    });
  }

  return { element, paint };
}
