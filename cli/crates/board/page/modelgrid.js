import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { openMenu, toggleMenu } from "./menu.js";
import { MODELS_WIDTH, SEARCHED, modelGroups } from "./modelmenu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows, nearest, stepped } from "./models.js";
import { t } from "./words.js";

const WIDTH = 500;
const EDGE = 16;
const SMALL_EFFORT = "low";
const MAIN = () => t("Main|agent");
const SMALL = () => t("Small|agent");
const NAMES = { main: MAIN, execute: MAIN, review: () => t("Review"), plan_small: SMALL, build_small: SMALL };
const STAGE_NAMES = { plan: () => t("Plan"), build: () => t("Build"), review: () => t("Review") };

export const OFF = "off";
export const STAGES = { plan: ["main", "plan_small"], build: ["execute", "build_small"], review: ["review"] };
export const TIERS = ["execute", "review", "plan_small", "build_small"];

export const tierName = (tier) => NAMES[tier]();

export function wholeName(tier) {
  const stage = Object.keys(STAGES).find((each) => STAGES[each].includes(tier));
  return [...new Set([STAGE_NAMES[stage](), tierName(tier)])].join(", ");
}

export function smallOf(lead, { smalls, models }) {
  const small = smalls?.[brandOf(lead)];
  return small && (!models?.length || models.includes(small)) ? small : lead;
}

function usualFor(now, tier) {
  const { model, effort } = now;
  if (tier === "review") return { model: OFF, effort };
  if (tier === "execute") return { model, effort };
  const lead = tier === "plan_small" ? model : chosenFor(now, "execute").model;
  return { model: smallOf(lead, now), effort: SMALL_EFFORT };
}

export function chosenFor(now, tier) {
  if (tier === "main") return { model: now.model, effort: now.effort, own: true };
  const own = now.tiers?.[tier] || {};
  const usual = usualFor(now, tier);
  return { model: own.model || usual.model || "", effort: own.effort || usual.effort || "", own: Boolean(own.model || own.effort) };
}

export function saidOf({ model, effort }) {
  if (model === OFF) return t("No model");
  return `${modelLabel(model)} ${effortLabel(effort)}`;
}

export function changedFor(now, tier, fields) {
  if (tier === "main") return fields;
  const usual = usualFor(now, tier);
  const next = Object.entries({ ...now.tiers?.[tier], ...fields }).filter(([part, value]) => value && (value === OFF || value !== usual[part]));
  const { [tier]: _, ...rest } = now.tiers || {};
  return { tiers: next.length ? { ...rest, [tier]: Object.fromEntries(next) } : rest };
}

function createDots(label, choose) {
  let at = -1;
  const dots = EFFORTS.map(() => h("span.grid-dot"));
  const element = h("div.grid-dots", { role: "slider", tabindex: "0", "aria-label": label, "aria-valuemin": "1", "aria-valuemax": String(EFFORTS.length) }, dots);

  function show(effort) {
    at = EFFORTS.findIndex((each) => each.value === effort);
    dots.forEach((dot, index) => dot.classList.toggle("on", index <= at));
    element.setAttribute("aria-valuenow", String(Math.max(at, 0) + 1));
    element.setAttribute("aria-valuetext", effortLabel(effort));
  }

  function go(next) {
    if (next !== at) choose(EFFORTS[next].value);
  }

  function aim(event) {
    const box = element.getBoundingClientRect();
    const step = box.width / EFFORTS.length;
    go(nearest((event.clientX - box.left - step / 2) / (box.width - step), EFFORTS.length));
  }

  element.addEventListener("keydown", (event) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    go(stepped(at, event.key, EFFORTS.length));
  });
  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    element.setPointerCapture(event.pointerId);
    element.focus({ preventScroll: true });
    aim(event);
  });
  element.addEventListener("pointermove", (event) => element.hasPointerCapture(event.pointerId) && aim(event));
  return { element, show };
}

function createRow(tier, now, choose) {
  const name = wholeName(tier);
  const level = h("span.grid-level");
  const model = h("button.grid-model", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => list() });
  const dots = createDots(`${name}, ${t("Effort")}`, (effort) => pick({ effort }));
  const element = h("div.grid-row", {}, h("span.grid-name", {}, tierName(tier)), model, dots.element, level);

  function pick(fields) {
    choose(changedFor(now(), tier, fields));
    paint();
  }

  function paint() {
    const chosen = chosenFor(now(), tier);
    const off = chosen.model === OFF;
    const said = off ? t("No model") : modelLabel(chosen.model);
    replace(model, off ? icon("person") : logo(brandOf(chosen.model || now().model)), h("span", {}, said), icon("down"));
    model.setAttribute("aria-label", `${name}, ${t("Model")}: ${said}`);
    level.textContent = off ? "" : effortLabel(chosen.effort);
    element.classList.toggle("off", off);
    dots.show(chosen.effort);
    element.classList.toggle("shared", !chosen.own);
  }

  function list() {
    const chosen = chosenFor(now(), tier);
    const none = { label: t("No model"), on: chosen.model === OFF, run: () => pick({ model: OFF, effort: "" }) };
    const rows = modelRows(now().models, chosen.model === OFF ? "" : chosen.model, "");
    const groups = [...(tier === "review" ? [{ items: [none] }] : []), ...modelGroups(rows, (value) => pick({ model: value }))];
    toggleMenu({ anchor: model, side: "auto", label: `${name}, ${t("Model")}`, title: `${t("Model")} · ${name}`, width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…"), groups });
  }

  paint();
  return { element, list, focus: () => (element.classList.contains("off") ? model : dots.element).focus({ preventScroll: true }) };
}

function createGroup(stage, rows, alone) {
  const headed = !alone && STAGES[stage].length > 1;
  return h("div.grid-group", { role: "group", "aria-label": STAGE_NAMES[stage]() }, headed ? h("p.grid-stage", { "aria-hidden": "true" }, STAGE_NAMES[stage]()) : null, STAGES[stage].map((tier) => rows[tier].element));
}

export function openModels({ anchor, side, now, choose, stage = "", left = null }) {
  const lead = stage ? STAGES[stage][0] : "main";
  const level = h("span.grid-level");
  const dots = createDots(t("Effort"), (effort) => pick({ effort }));
  let wide = false;

  function pick(fields) {
    choose(changedFor(now(), lead, fields));
    paint();
  }

  function paint() {
    const { effort } = chosenFor(now(), lead);
    dots.show(effort);
    level.textContent = effortLabel(effort);
  }

  const chosen = chosenFor(now(), lead);
  const none = { label: t("No model"), icon: "person", on: chosen.model === OFF, run: () => pick({ model: OFF, effort: "" }) };
  const rows = modelRows(now().models, chosen.model === OFF ? "" : chosen.model, "");
  const more = { label: t("More options"), icon: "sliders", run: () => ((wide = true), openGrid({ anchor, side, now, choose, left, ...(stage ? { stages: [stage] } : {}) })) };
  const kept = (event) => event.key !== "Escape" && event.stopPropagation();
  paint();
  return openMenu({
    anchor,
    side,
    label: t("Model and effort"),
    width: MODELS_WIDTH,
    search: rows.length > SEARCHED,
    placeholder: t("Search…"),
    head: h("div.grid-one", { onkeydown: kept }, h("span", {}, t("Effort")), dots.element, level),
    groups: [...(lead === "review" ? [{ items: [none] }] : []), ...modelGroups(rows, (value) => pick({ model: value })), { items: [more] }],
    left: () => setTimeout(() => !wide && left?.(), 0),
  });
}

export function openGrid({ anchor, side, now, choose, stages = Object.keys(STAGES), listing = "", left = null }) {
  const rows = Object.fromEntries(stages.flatMap((stage) => STAGES[stage]).map((each) => [each, createRow(each, now, choose)]));
  const kept = (event) => event.key !== "Escape" && event.stopPropagation();
  const head = h("div.grid", { onkeydown: kept }, stages.map((stage) => createGroup(stage, rows, stages.length === 1)));
  const close = openMenu({ anchor, left, label: t("Model and effort"), side, width: Math.min(WIDTH, window.innerWidth - EDGE), head, groups: [], className: "pick" });
  rows[listing || STAGES[stages[0]][0]].focus();
  if (listing) rows[listing].list();
  return close;
}
