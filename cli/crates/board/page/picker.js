import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { openMenu, toggleMenu } from "./menu.js";
import { MODELS_WIDTH, SEARCHED, modelGroups } from "./modelmenu.js";
import { EFFORTS, effortAt, effortLabel, modelLabel, modelRows, nearest, stepped } from "./models.js";
import { t } from "./words.js";

const SIDE = "top-end";
const WIDTH = 240;

function named({ model, effort }) {
  return `${modelLabel(model)} ${effortLabel(effort)}`;
}

function createSlider(effort, choose, close) {
  const last = EFFORTS.length - 1;
  let at = effortAt(effort);
  const ticks = EFFORTS.map((_, index) => h("span.power-tick", { style: { left: `${(index / last) * 100}%` } }));
  const lane = h("span.power-lane", {}, ticks, h("span.power-rail", {}, h("span.power-thumb")));
  const ends = h("span.power-ends", { "aria-hidden": "true" }, h("span", {}, t("Faster")), h("span", {}, t("Smarter")));
  const element = h("div.power", { role: "slider", tabindex: "0", "aria-label": t("Effort"), "aria-valuemin": "1", "aria-valuemax": String(EFFORTS.length), "aria-keyshortcuts": "ArrowLeft ArrowRight" }, h("span.power-track", {}, h("span.power-fill"), lane), ends);

  function paint() {
    element.style.setProperty("--p", String(at / last));
    element.setAttribute("aria-valuenow", String(at + 1));
    element.setAttribute("aria-valuetext", EFFORTS[at].label());
    ticks.forEach((tick, index) => tick.classList.toggle("on", index <= at));
  }

  function go(next) {
    if (next === at) return;
    at = next;
    paint();
    choose(EFFORTS[at].value);
  }

  function aim(event) {
    const box = lane.getBoundingClientRect();
    go(nearest((event.clientX - box.left) / box.width, EFFORTS.length));
  }

  function sliding(on) {
    element.closest(".sel")?.classList.toggle("sliding", on);
  }

  element.addEventListener("keydown", (event) => {
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      return go(stepped(at, event.key, EFFORTS.length));
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      event.stopPropagation();
      return close();
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      event.stopPropagation();
      element.closest(".sel")?.querySelector(".sel-list")?.focus();
    }
  });
  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    element.setPointerCapture(event.pointerId);
    element.focus({ preventScroll: true });
    sliding(true);
    aim(event);
  });
  element.addEventListener("pointermove", (event) => element.hasPointerCapture(event.pointerId) && aim(event));
  const done = () => sliding(false);
  element.addEventListener("pointerup", done);
  element.addEventListener("pointercancel", done);
  element.addEventListener("lostpointercapture", done);

  paint();
  return { element, focus: () => element.focus({ preventScroll: true }) };
}

export function createPicker({ now, choose }) {
  const button = h("button.drop.pick", { type: "button", "aria-haspopup": "dialog", onclick: () => toggle() });

  function paint() {
    const { model, effort } = now();
    replace(button, model ? h("span.pick-logo", {}, logo(brandOf(model))) : null, h("span.pick-model", {}, modelLabel(model)), h("span.pick-effort", {}, effortLabel(effort)), h("span.glyph", {}, icon("down")));
    button.setAttribute("aria-label", t("Model and effort: {}", named({ model, effort })));
  }

  function dress(box, view, back) {
    if (!box) return;
    box.classList.add("pick", `at-${view}`);
    if (!back) return;
    box.addEventListener("keydown", (event) => {
      if (event.target.value) return;
      if (event.key === "ArrowLeft") {
        event.preventDefault();
        return back();
      }
      if (event.key === "ArrowRight") box.querySelector('.sel-row[aria-selected="true"]')?.click();
    });
  }

  function show(head, groups, instant, more = {}) {
    const close = openMenu({ anchor: button, label: t("Model and effort"), side: SIDE, width: WIDTH, head, groups, instant, ...more });
    return { close, box: head.closest(".sel") };
  }

  function power(instant = false) {
    const { model, effort } = now();
    let close = () => {};
    const slider = createSlider(effort, (value) => choose({ effort: value }), () => close(true));
    const opened = show(slider.element, [{ items: [{ label: t("Model"), side: [modelLabel(model), icon("right")], run: list }] }], instant);
    close = opened.close;
    dress(opened.box, "power", null);
    slider.focus();
  }

  function list() {
    const { models, model } = now();
    const back = () => power(true);
    const head = h("button.pick-head", { type: "button", onclick: back }, icon("left"), h("span", {}, t("Model")));
    const rows = modelRows(models, model, "");
    const groups = modelGroups(rows, (value) => (choose({ model: value }), back()));
    dress(show(head, groups, true, { width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…") }).box, "list", back);
  }

  function toggle() {
    if (button.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor: button });
    power();
  }

  function open(view) {
    if (view === "model") return list();
    power();
  }

  return { button, paint, open };
}
