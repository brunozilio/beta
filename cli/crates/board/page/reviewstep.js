import { h, icon, replace } from "./dom.js";
import { glyph } from "./glyphs.js";
import { deliverBlocked, mergeBlocked } from "./reviewfiles.js";
import { t } from "./words.js";

export const PIECES = 16;
export const SETTLE = 500;
const REVIEWING = ["mark", "next", "view"];
const TONES = { failing: ["stop", "fail"], pending: ["wait", "wait"] };

export function nextOf({ card, may, done, all, clustered, here }) {
  const pull = card.pull;
  if (pull?.state === "MERGED") return { kind: "merged", why: "", tone: "" };
  if (done < all) return { kind: clustered ? (here ? "next" : "mark") : "view", why: "", tone: "" };
  if (!pull) return { kind: "open", why: deliverBlocked(card, may), tone: "" };
  const why = mergeBlocked(card, may);
  return { kind: "merge", why, tone: why && may.drive && pull.state !== "CLOSED" ? pull.checks : "" };
}

const keyOf = (kind) => (REVIEWING.includes(kind) ? "step:review" : `step:${kind}`);

export function createStep({ id = "", onMark, onNext, onView, onOpen, onMerge, onMethod, clock = Date.now }) {
  const label = h("span.rv-said");
  const undo = h("button.btn.ghost.rv-undo", { type: "button", "data-focus": "step:undo", "data-keys": "R", onclick: onMark }, t("Undo"));
  const track = h("div.rv-pieces", { "aria-hidden": "true" });
  const progress = h("div.rv-reviewed", {}, h("div.rv-reviewed-line", {}, label, undo), track);
  const main = h("div.rv-main-step");
  const quiet = h("div.rv-verdict-row");
  const element = h("section.rv-verdict", { tabindex: "-1", "aria-label": t("Next step") }, progress, main, quiet);
  const method = h("button.btn.rv-method", { type: "button", "data-focus": "step:method", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": t("Merge method"), "data-tip": t("Merge method"), onclick: () => (shut = onMethod(method)) }, icon("down"));
  const whyId = `rv-why-${id}`;
  let shown = "";
  let since = 0;
  let shut = null;

  const settled = (run) => () => clock() - since >= SETTLE && run();

  function paintProgress({ done, all, clustered, here }, merged) {
    progress.hidden = merged;
    label.textContent = clustered ? t("{} of {} reviewed", done, all) : t("{} of {} viewed", done, all);
    undo.hidden = !here;
    const whole = all > PIECES;
    const count = whole ? 1 : all;
    if (track.children.length !== count) replace(track, Array.from({ length: count }, () => h("i", {}, h("b"))));
    track.classList.toggle("all", done === all);
    [...track.children].forEach((piece, at) => piece.style.setProperty("--full", String(whole ? done / all : at < done ? 1 : 0)));
  }

  function button(kind, blocked, run, ...inside) {
    return h("button.btn.primary.rv-wide", { type: "button", "data-focus": keyOf(kind), "aria-disabled": blocked ? "true" : null, "aria-describedby": blocked ? whyId : null, onclick: () => !blocked && run() }, ...inside);
  }

  function mergeOf(why, { busy, method: chosen }, may) {
    const go = button("merge", why, settled(onMerge), busy === "merge" ? t("Merging…") : [chosen.short, h("kbd", { "aria-hidden": "true" }, "M")]);
    if (!why) go.setAttribute("data-tip", chosen.long);
    if (!may.drive) return go;
    method.classList.toggle("primary", !why);
    return h("div.rv-merge", { role: "group", "aria-label": t("Merge") }, go, method);
  }

  function actionOf(next, view) {
    if (next.kind === "merged") return h("div.rv-merged", { role: "status" }, icon("merged"), t("Merged"), h("span", {}, `#${view.card.pull.number}`));
    if (next.kind === "mark") return button("mark", "", onMark, t("Mark reviewed"), h("kbd", { "aria-hidden": "true" }, "R"));
    if (next.kind === "next") return button("next", "", onNext, t("Next cluster"));
    if (next.kind === "view") return button("view", "", onView, t("Mark as viewed"));
    if (next.kind === "open") return button("open", next.why, settled(onOpen), icon("pull"), view.busy === "deliver" ? t("Opening…") : t("Open pull request"));
    return mergeOf(next.why, view, view.may);
  }

  function whyOf({ why, tone }) {
    if (!why) return null;
    const [look, mark] = TONES[tone] || ["", ""];
    return h(`p.rv-why${look ? `.${look}` : ""}`, { id: whyId }, mark ? glyph(mark, 14) : null, why);
  }

  function update(view, actions) {
    const next = nextOf(view);
    if (REVIEWING.includes(shown) && !REVIEWING.includes(next.kind)) since = clock();
    shown = next.kind;
    keepFocus(element, () => {
      paintProgress(view, next.kind === "merged");
      replace(main, actionOf(next, view), whyOf(next));
      replace(quiet, actions);
      quiet.hidden = !actions;
    });
    if (main.contains(method)) return;
    shut?.(false);
    shut = null;
  }

  function focus() {
    const found = [...main.querySelectorAll("[data-focus]")].find((each) => each.getAttribute("data-focus") === keyOf("mark"));
    (found || element).focus({ preventScroll: true });
  }

  return { element, update, focus };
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
