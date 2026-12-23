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

function usualFor({ shared, base }, tier) {
  if (tier === "review") return [shared?.review, { model: OFF }];
  if (tier === "execute") return [shared?.execute, base];
  return [shared?.[tier], shared?.small, { effort: SMALL_EFFORT }];
}

export function chosenFor(now, tier) {
  if (tier === "main") return { model: now.model, effort: now.effort, own: true };
  const own = now.tiers?.[tier] || {};
  const from = [own, ...usualFor(now, tier)];
  const part = (name) => from.map((each) => each?.[name]).find(Boolean) || "";
  return { model: part("model"), effort: part("effort"), own: Boolean(own.model || own.effort) };
}

export function levelLabel(effort) {
  return effort ? effortLabel(effort) : t("Default|effort");
}

export function saidOf({ model, effort }) {
  if (model === OFF) return t("No model");
  return `${modelLabel(model)} ${levelLabel(effort)}`;
}

export function changedFor(now, tier, fields) {
  if (tier === "main") return fields;
  const usual = chosenFor({ shared: now.shared, base: now.base }, tier);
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
    element.setAttribute("aria-valuetext", levelLabel(effort));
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

function createRow(tier, now, choose, usual) {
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
    level.textContent = off ? "" : levelLabel(chosen.effort);
    element.classList.toggle("off", off);
    dots.show(chosen.effort);
    element.classList.toggle("shared", !chosen.own);
  }

  function list() {
    const chosen = chosenFor(now(), tier);
    const given = chosenFor({ shared: now().shared, base: now().base }, tier).model;
    const standard = { label: t("Default"), side: given === OFF ? t("No model") : given ? modelLabel(given) : "", on: !chosen.own, run: () => pick({ model: "", effort: "" }) };
    const forget = { label: t("Clear default"), run: () => usual.clear(tier) };
    const none = { label: t("No model"), on: chosen.own && chosen.model === OFF, run: () => pick({ model: OFF, effort: "" }) };
    const first = [standard, ...(tier === "review" ? [none] : []), ...(usual && now().shared?.[tier] ? [forget] : [])];
    const rows = modelRows(now().models, chosen.model === OFF ? "" : chosen.model, "").map((row) => ({ ...row, on: row.on && chosen.own }));
    const groups = [...(tier === "main" ? [] : [{ items: first }]), ...modelGroups(rows, (value) => pick({ model: value }))];
    toggleMenu({ anchor: model, side: "auto", label: `${name}, ${t("Model")}`, title: `${t("Model")} · ${name}`, width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…"), groups });
  }

  paint();
  return { element, list, focus: () => (element.classList.contains("off") ? model : dots.element).focus({ preventScroll: true }) };
}

function createGroup(stage, rows, alone) {
  const headed = !alone && STAGES[stage].length > 1;
  return h("div.grid-group", { role: "group", "aria-label": STAGE_NAMES[stage]() }, headed ? h("p.grid-stage", { "aria-hidden": "true" }, STAGE_NAMES[stage]()) : null, STAGES[stage].map((tier) => rows[tier].element));
}

export function openGrid({ anchor, side, now, choose, usual = null, stages = Object.keys(STAGES), listing = "" }) {
  const changed = (fields) => {
    choose(fields);
    settle();
  };
  const rows = Object.fromEntries(stages.flatMap((stage) => STAGES[stage]).map((each) => [each, createRow(each, now, changed, usual)]));
  const kept = (event) => event.key !== "Escape" && event.stopPropagation();
  const keep = h("button.btn.grid-keep", { type: "button", onclick: () => (toggleMenu({ anchor }), usual.keep()) }, t("Use in every new task"));
  const settle = () => (keep.hidden = !usual?.lines().length);
  settle();
  const head = h("div.grid", { onkeydown: kept }, stages.map((stage) => createGroup(stage, rows, stages.length === 1)), keep);
  openMenu({ anchor, label: t("Model and effort"), side, width: Math.min(WIDTH, window.innerWidth - EDGE), head, groups: [], className: "pick" });
  rows[listing || STAGES[stages[0]][0]].focus();
  if (listing) rows[listing].list();
}
