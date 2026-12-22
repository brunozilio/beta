import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { openMenu, toggleMenu } from "./menu.js";
import { MODELS_WIDTH, SEARCHED, modelGroups } from "./modelmenu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows, nearest, powerOf, stepped } from "./models.js";
import { t } from "./words.js";

const SIDE = "top-end";
const WIDTH = 240;

function named({ model, effort }) {
  return `${modelLabel(model)} ${effortLabel(effort)}`;
}

function createSlider(power, choose, close) {
  let at = power.at;
  const ticks = power.stops.map((_, index) => h("span.power-tick", { style: { left: `${(index / (power.stops.length - 1)) * 100}%` } }));
  const track = h("span.power-track", {}, h("span.power-fill"), ticks, h("span.power-rail", {}, h("span.power-thumb")));
  const ends = h("span.power-ends", { "aria-hidden": "true" }, h("span", {}, t("Faster")), h("span", {}, t("Smarter")));
  const element = h("div.power", { role: "slider", tabindex: "0", "aria-label": t("Power"), "aria-valuemin": "1", "aria-valuemax": String(power.stops.length), "aria-keyshortcuts": "ArrowLeft ArrowRight" }, track, ends);

  function paint() {
    element.style.setProperty("--p", String(at / (power.stops.length - 1)));
    element.setAttribute("aria-valuenow", String(at + 1));
    element.setAttribute("aria-valuetext", named(power.stops[at]));
    ticks.forEach((tick, index) => tick.classList.toggle("on", index <= at));
  }

  function go(next) {
    if (next === at) return;
    at = next;
    paint();
    choose(power.stops[at]);
  }

  function aim(event) {
    const box = track.getBoundingClientRect();
    go(nearest((event.clientX - box.left) / box.width, power.stops.length));
  }

  function sliding(on) {
    element.closest(".sel")?.classList.toggle("sliding", on);
  }

  element.addEventListener("keydown", (event) => {
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      return go(stepped(at, event.key, power.stops.length));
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

export function createPicker({ now, choose, reset }) {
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
    const { models, model, effort } = now();
    const reach = powerOf(models, model, effort);
    if (reach.at < 0) return advanced(instant);
    let close = () => {};
    const slider = createSlider(reach, (stop) => choose(stop), () => close(true));
    const opened = show(slider.element, [{ items: [{ label: t("Advanced"), side: icon("right"), run: () => advanced(true) }] }], instant);
    close = opened.close;
    dress(opened.box, "power", null);
    slider.focus();
  }

  function advanced(instant = false) {
    const { models, model, effort } = now();
    const range = powerOf(models, model, effort).range;
    const head = range
      ? h("button.pick-head", { type: "button", onclick: () => power(true) }, h("span", {}, t("Advanced")), icon("down"))
      : h("button.pick-head", { type: "button", onclick: () => (reset(), power(true)) }, h("span", {}, t("Reset to default")));
    const items = [
      { label: t("Model"), side: [modelLabel(model), icon("right")], run: () => list("model") },
      { label: t("Effort"), side: [effortLabel(effort), icon("right")], run: () => list("effort") },
    ];
    dress(show(head, [{ items }], instant).box, "advanced", () => power(true));
  }

  function list(kind) {
    const { models, model, effort } = now();
    const back = () => advanced(true);
    const head = h("button.pick-head", { type: "button", onclick: back }, icon("left"), h("span", {}, kind === "model" ? t("Model") : t("Effort")));
    const pick = (chosen) => (choose(chosen), back());
    if (kind === "effort") {
      const items = EFFORTS.map((each) => ({ label: each.label(), on: each.value === effort, run: () => pick({ effort: each.value }) }));
      return dress(show(head, [{ items }], true).box, "list", back);
    }
    const rows = modelRows(models, model, "");
    const groups = modelGroups(rows, (value) => pick({ model: value }));
    dress(show(head, groups, true, { width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…") }).box, "list", back);
  }

  function toggle() {
    if (button.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor: button });
    power();
  }

  function open(view) {
    if (view === "effort") return list("effort");
    power();
  }

  return { button, paint, open };
}
