import { h, icon, replace } from "./dom.js";
import { deliverBlocked } from "./reviewfiles.js";
import { t } from "./words.js";

export const PIECES = 16;
export const SETTLE = 500;
const REVIEWING = ["mark", "next", "view"];

export function nextOf({ card, may, done, all, clustered, here }) {
  if (card.pull?.state !== "MERGED" && done < all) return { kind: clustered ? (here ? "next" : "mark") : "view", why: "" };
  return card.pull ? { kind: "pull", why: "" } : { kind: "open", why: deliverBlocked(card, may) };
}

const keyOf = (kind) => (REVIEWING.includes(kind) ? "step:review" : `step:${kind}`);

export function createStep({ id = "", onMark, onNext, onView, onOpen, clock = Date.now }) {
  const label = h("span.rv-said");
  const undo = h("button.btn.ghost.rv-undo", { type: "button", "data-focus": "step:undo", "data-keys": "R", onclick: onMark }, t("Undo"));
  const track = h("div.rv-pieces", { "aria-hidden": "true" });
  const progress = h("div.rv-reviewed", {}, h("div.rv-reviewed-line", {}, label, undo), track);
  const main = h("div.rv-main-step");
  const quiet = h("div.rv-verdict-row");
  const element = h("section.rv-verdict", { tabindex: "-1", "aria-label": t("Next step") }, progress, main, quiet);
  const whyId = `rv-why-${id}`;
  let shown = "";
  let since = 0;
  let quieter = false;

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
    return h(`button.btn.rv-wide${quieter ? "" : ".primary"}`, { type: "button", "data-focus": keyOf(kind), "aria-disabled": blocked ? "true" : null, "aria-describedby": blocked ? whyId : null, onclick: () => !blocked && run() }, ...inside);
  }

  function actionOf(next, view) {
    if (next.kind === "pull") return null;
    if (next.kind === "mark") return button("mark", "", onMark, t("Mark reviewed"), h("kbd", { "aria-hidden": "true" }, "R"));
    if (next.kind === "next") return button("next", "", onNext, t("Next cluster"));
    if (next.kind === "view") return button("view", "", onView, t("Mark as viewed"));
    return button("open", next.why, settled(onOpen), icon("pull"), view.busy === "deliver" ? t("Opening…") : t("Open pull request"));
  }

  const whyOf = ({ why }) => (why ? h("p.rv-why", { id: whyId }, why) : null);

  function update(view, actions) {
    const next = nextOf(view);
    if (REVIEWING.includes(shown) && !REVIEWING.includes(next.kind)) since = clock();
    shown = next.kind;
    quieter = Boolean(view.quiet);
    keepFocus(element, () => {
      paintProgress(view, view.card.pull?.state === "MERGED");
      main.hidden = next.kind === "pull";
      replace(main, actionOf(next, view), whyOf(next));
      replace(quiet, actions);
      quiet.hidden = !actions;
    });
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
