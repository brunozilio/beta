import { h, icon, replace } from "./dom.js";
import { agentBusy } from "./stopping.js";
import { t } from "./words.js";

export const SETTLE = 500;
const REVIEWING = ["mark", "next", "view"];

export function nextOf({ card, may, done, all, clustered, here }) {
  if (card.pull?.state !== "MERGED" && done < all) return { kind: clustered ? (here ? "next" : "mark") : "view", why: "" };
  if (card.pull) return { kind: "pull", why: "" };
  return may.drive ? { kind: "open", why: agentBusy(card) } : { kind: "", why: "" };
}

const keyOf = (kind) => (REVIEWING.includes(kind) ? "step:review" : `step:${kind}`);

export function createStep({ onMark, onNext, onView, onOpen, clock = Date.now }) {
  const main = h("div.rv-main-step");
  const quiet = h("div.rv-verdict-row");
  const element = h("section.rv-verdict", { tabindex: "-1", "aria-label": t("Next step") }, main, quiet);
  let shown = "";
  let since = 0;

  const settled = (run) => () => clock() - since >= SETTLE && run();

  function actionOf({ kind, why }, { busy, quiet: second }) {
    const button = (run, ...inside) => h(`button.btn.rv-step-go${second ? ".ghost" : ".primary"}`, { type: "button", "data-focus": keyOf(kind), "aria-disabled": why ? "true" : null, "aria-description": why || null, "data-tip": why || null, "data-side": "top", onclick: () => !why && run() }, ...inside);
    if (kind === "mark") return button(onMark, t("Mark reviewed"), h("kbd", { "aria-hidden": "true" }, "R"));
    if (kind === "next") return button(onNext, t("Next cluster"));
    if (kind === "view") return button(onView, t("Mark as viewed"));
    return kind === "open" ? button(settled(onOpen), icon("pull"), busy === "deliver" ? t("Opening…") : t("Open pull request")) : null;
  }

  function undoOf({ card, here }) {
    if (!here || card.pull?.state === "MERGED") return null;
    return h("button.btn.ghost.rv-undo", { type: "button", "data-focus": "step:undo", "data-keys": "R", "data-tip": t("Undo"), "data-side": "top", onclick: settled(onMark) }, t("Undo"));
  }

  function update(view, actions = []) {
    const next = nextOf(view);
    if (REVIEWING.includes(shown) && !REVIEWING.includes(next.kind)) since = clock();
    shown = next.kind;
    const step = actionOf(next, view);
    const row = [view.quiet ? step : null, undoOf(view), ...actions].filter(Boolean);
    keepFocus(element, () => {
      replace(main, view.quiet ? null : step);
      replace(quiet, row);
      main.hidden = Boolean(view.quiet) || !step;
      quiet.hidden = !row.length;
    });
  }

  function focus() {
    const found = [...element.querySelectorAll("[data-focus]")].find((each) => each.getAttribute("data-focus") === keyOf("mark"));
    (found || element).focus({ preventScroll: true });
  }

  return { element, update, focus, settled };
}

export function keepFocus(root, paint) {
  const held = document.activeElement;
  const inside = held && held !== root && root.contains(held);
  const key = inside ? held.getAttribute("data-focus") : "";
  paint();
  if (!inside || (root.contains(held) && !held.hidden)) return;
  const again = key && [...root.querySelectorAll("[data-focus]")].find((each) => each.getAttribute("data-focus") === key && !each.hidden);
  (again || root).focus({ preventScroll: true });
}
