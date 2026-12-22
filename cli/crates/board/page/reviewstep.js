import { h, replace } from "./dom.js";
import { passed, unopened } from "./pulls.js";
import { agentBusy } from "./stopping.js";
import { t } from "./words.js";

export const SETTLE = 500;
const REVIEWING = ["mark", "next", "view"];

export function nextOf({ card, may, done, all, clustered, here }) {
  if (unopened(card) && passed(card)) return { kind: "pull", why: "" };
  if (card.pull?.state !== "MERGED" && done < all) return { kind: clustered ? (here ? "next" : "mark") : "view", why: "" };
  return { kind: card.pull ? "pull" : "", why: "" };
}

export function stepsOf(view) {
  const { card, may, found = 0 } = view;
  const ends = unopened(card) && !passed(card) && may.approve;
  return [found > 1 && may.drive ? { kind: "fix", why: "" } : null, ends ? { kind: "finish", why: agentBusy(card) } : null, nextOf(view)].filter((each) => each?.kind);
}

const keyOf = (kind) => (REVIEWING.includes(kind) ? "step:review" : `step:${kind}`);

export function createStep({ onMark, onNext, onView, onFinish, onFix, clock = Date.now }) {
  const main = h("div.rv-main-step");
  const quiet = h("div.rv-verdict-row");
  const element = h("section.rv-verdict", { tabindex: "-1", "aria-label": t("Next step") }, main, quiet);
  let shown = "";
  let since = 0;

  const settled = (run) => () => clock() - since >= SETTLE && run();

  function actionOf({ kind, why }, { busy, quiet: second }) {
    const button = (run, ...inside) => h(`button.btn.rv-step-go${second ? ".ghost" : ".primary"}`, { type: "button", "data-focus": keyOf(kind), "aria-disabled": why ? "true" : null, "aria-description": why || null, "data-tip": why || null, "data-side": "top", onclick: () => !why && run() }, ...inside);
    if (kind === "fix") return button(settled(onFix), busy === "opinion:fixall" ? t("Sending…") : t("Fix all"));
    if (kind === "mark") return button(onMark, t("Mark reviewed"), h("kbd", { "aria-hidden": "true" }, "R"));
    if (kind === "next") return button(onNext, t("Next cluster"));
    if (kind === "view") return button(onView, t("Mark as viewed"));
    return kind === "finish" ? button(settled(onFinish), t("Approve and open PR")) : null;
  }

  function undoOf({ card, here }) {
    if (!here || card.pull?.state === "MERGED") return null;
    return h("button.btn.ghost.rv-undo", { type: "button", "data-focus": "step:undo", "data-keys": "R", "data-tip": t("Undo"), "data-side": "top", onclick: settled(onMark) }, t("Undo"));
  }

  function update(view, actions = []) {
    const [first = { kind: "" }, ...others] = stepsOf(view);
    if (REVIEWING.includes(shown) && !REVIEWING.includes(first.kind)) since = clock();
    shown = first.kind;
    const step = actionOf(first, view);
    const after = others.map((each) => actionOf(each, { ...view, quiet: true }));
    const row = [view.quiet ? step : null, ...after, undoOf(view), ...actions].filter(Boolean);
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
