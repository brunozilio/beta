import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { openMenu, toggleMenu } from "./menu.js";
import { MODELS_WIDTH, SEARCHED, modelGroups } from "./modelmenu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows, nearest, stepped } from "./models.js";
import { t } from "./words.js";

const WIDTH = 500;
const EDGE = 16;
const SMALL_EFFORT = "low";
const NAMES = { main: () => t("Main|agent"), execute: () => t("Execute|agent"), review: () => t("Review"), small: () => t("Small|agent") };

export const TIERS = ["execute", "review", "small"];

export const tierName = (tier) => NAMES[tier]();

export function chosenFor(now, tier) {
  if (tier === "main") return { model: now.model, effort: now.effort, own: true };
  const own = now.tiers?.[tier] || {};
  const shared = now.shared?.[tier] || {};
  const usual = tier === "small" ? SMALL_EFFORT : "";
  return { model: own.model || shared.model || "", effort: own.effort || shared.effort || usual, own: Boolean(own.model || own.effort) };
}

export function levelLabel(effort) {
  return effort ? effortLabel(effort) : t("Default|effort");
}

export function saidOf({ model, effort }) {
  return `${modelLabel(model)} ${levelLabel(effort)}`;
}

export function changedFor(now, tier, fields) {
  if (tier === "main") return fields;
  const usual = chosenFor({ shared: now.shared }, tier);
  const next = Object.entries({ ...now.tiers?.[tier], ...fields }).filter(([part, value]) => value && value !== usual[part]);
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
  const name = tierName(tier);
  const level = h("span.grid-level");
  const model = h("button.grid-model", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => list() });
  const dots = createDots(`${name}, ${t("Effort")}`, (effort) => pick({ effort }));
  const element = h(`div.grid-row${tier === "main" ? ".lead" : ""}`, {}, h("span.grid-name", {}, name), model, dots.element, level);

  function pick(fields) {
    choose(changedFor(now(), tier, fields));
    paint();
  }

  function paint() {
    const chosen = chosenFor(now(), tier);
    replace(model, logo(brandOf(chosen.model || now().model)), h("span", {}, modelLabel(chosen.model)), icon("down"));
    model.setAttribute("aria-label", `${name}, ${t("Model")}: ${modelLabel(chosen.model)}`);
    level.textContent = levelLabel(chosen.effort);
    dots.show(chosen.effort);
    element.classList.toggle("shared", !chosen.own);
  }

  function list() {
    const chosen = chosenFor(now(), tier);
    const given = chosenFor({ shared: now().shared }, tier).model;
    const standard = { label: t("Default"), side: given ? modelLabel(given) : "", on: !chosen.own, run: () => pick({ model: "", effort: "" }) };
    const forget = { label: t("Clear default"), run: () => usual.clear(tier) };
    const rows = modelRows(now().models, chosen.model, "").map((row) => ({ ...row, on: row.on && chosen.own }));
    const groups = [...(tier === "main" ? [] : [{ items: usual && now().shared?.[tier] ? [standard, forget] : [standard] }]), ...modelGroups(rows, (value) => pick({ model: value }))];
    toggleMenu({ anchor: model, side: "auto", label: `${name}, ${t("Model")}`, width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…"), groups });
  }

  paint();
  return { element, list, focus: () => dots.element.focus({ preventScroll: true }) };
}

export function openGrid({ anchor, side, now, choose, usual = null, tier = "main", listing = "" }) {
  const changed = (fields) => {
    choose(fields);
    settle();
  };
  const rows = Object.fromEntries(["main", ...TIERS].map((each) => [each, createRow(each, now, changed, usual)]));
  const kept = (event) => event.key !== "Escape" && event.stopPropagation();
  const keep = h("button.btn.grid-keep", { type: "button", onclick: () => (toggleMenu({ anchor }), usual.keep()) }, t("Use in every new task"));
  const settle = () => (keep.hidden = !usual?.lines().length);
  settle();
  const head = h("div.grid", { onkeydown: kept }, Object.values(rows).map((row) => row.element), keep);
  openMenu({ anchor, label: t("Model and effort"), side, width: Math.min(WIDTH, window.innerWidth - EDGE), head, groups: [], className: "pick" });
  rows[tier].focus();
  if (listing) rows[listing].list();
}
