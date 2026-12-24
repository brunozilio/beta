import { h } from "./dom.js";
import { api, attempt, card as cardOf, mayOn } from "./app.js";
import { PRIORITIES, priorityMarkup, priorityName, priorityOf, priorityTip } from "./cardview.js";
import { toggleMenu } from "./menu.js";
import { typing } from "./rail.js";
import { t } from "./words.js";

const openers = new WeakMap();

function svg(markup, size, view, paint) {
  const span = document.createElement("span");
  span.innerHTML = `<svg width="${size}" height="${size}" viewBox="0 0 ${view} ${view}" ${paint} aria-hidden="true">${markup}</svg>`;
  return span.firstElementChild;
}

function glyph(level) {
  return h(`span.prio.${level}`, {}, svg(priorityMarkup(level), 16, 16, 'fill="currentColor"'));
}

async function change(id, body, local, update) {
  const card = cardOf(id);
  if (!card) return;
  const before = Object.fromEntries(Object.keys(local).map((key) => [key, card[key] ?? null]));
  Object.assign(card, local);
  update();
  const done = await attempt(() => api("PATCH", `/api/cards/${id}`, body));
  if (done) return;
  Object.assign(cardOf(id) || {}, before);
  update();
}

function prioritize(card, anchor, instant, update) {
  const now = priorityOf(card);
  toggleMenu({
    anchor,
    label: t("Change priority…"),
    placeholder: t("Change priority…"),
    search: true,
    keycap: "P",
    numbers: true,
    instant,
    side: "bottom-end",
    groups: [{ items: PRIORITIES.map((each) => ({ label: each.label(), icon: glyph(each.id), on: each.id === now, run: () => change(card.id, { priority: each.id }, { priority: each.id, priorityBy: "hand" }, update) })) }],
  });
}

export function cardProps(card, update) {
  const level = priorityOf(card);
  const label = t("Priority: {}", priorityName(level));
  if (!mayOn(card).drive) return h("span.card-prop.card-prio.still", { "data-tip": label, "data-side": "top", role: "img", "aria-label": label }, glyph(level));
  const element = h("button.card-prop.card-prio", { type: "button", "aria-label": label, "aria-haspopup": "dialog", "aria-expanded": "false", "data-tip": priorityTip(card), "data-keys": "P", "data-side": "top", draggable: "false", onclick: () => prioritize(card, element, false, update) }, glyph(level));
  openers.set(element, (instant) => prioritize(card, element, instant, update));
  return element;
}

export function watchCardKeys(columns, act = () => {}) {
  let near = "";
  const over = (event) => (near = event.target.closest?.(".card")?.dataset.id || "");
  const out = () => (near = "");
  const key = (event) => {
    if (!["p", "m"].includes(event.key) || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
    const held = document.activeElement?.closest?.(".columns .card");
    const found = held || (near && columns.querySelector(`.card[data-id="${CSS.escape(near)}"]`));
    if (event.key === "m") return found && (event.preventDefault(), act(found.dataset.id, found));
    const button = found?.querySelector("button.card-prio");
    if (!button) return;
    event.preventDefault();
    button.focus({ preventScroll: true });
    openers.get(button)?.(true);
  };
  columns.addEventListener("pointerover", over);
  columns.addEventListener("pointerleave", out);
  window.addEventListener("keydown", key);
  return () => window.removeEventListener("keydown", key);
}
