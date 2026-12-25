import { h } from "./dom.js";
import { api, attempt, card as cardOf, mayOn } from "./app.js";
import { PRIORITIES, TYPES, priorityMarkup, priorityOf, prioritySaid, priorityTip, typeMarkup, typeOf, typeSaid } from "./cardview.js";
import { toggleMenu } from "./menu.js";
import { typing } from "./rail.js";
import { t } from "./words.js";

const openers = new WeakMap();
const sending = new Map();

function svg(markup, size, view, paint) {
  const span = document.createElement("span");
  span.innerHTML = `<svg width="${size}" height="${size}" viewBox="0 0 ${view} ${view}" ${paint} aria-hidden="true">${markup}</svg>`;
  return span.firstElementChild;
}

function glyph(level) {
  return h(`span.prio.${level}`, {}, svg(priorityMarkup(level), 16, 16, 'fill="currentColor"'));
}

const shows = (card, local) => Boolean(card && local) && Object.keys(local).every((key) => card[key] === local[key]);

async function change(id, body, local, update) {
  const card = cardOf(id);
  if (!card) return;
  const field = [id, ...Object.keys(body)].join(" ");
  const asked = sending.get(field) || { open: 0, last: 0, accepted: 0, kept: null, shown: null };
  sending.set(field, asked);
  if (!shows(card, asked.shown)) Object.assign(asked, { accepted: asked.last, kept: Object.fromEntries(Object.keys(local).map((key) => [key, card[key] ?? null])) });
  asked.shown = local;
  asked.open += 1;
  const turn = (asked.last += 1);
  Object.assign(card, local);
  update();
  const done = await attempt(() => api("PATCH", `/api/cards/${id}`, body));
  if (done && turn > asked.accepted) Object.assign(asked, { accepted: turn, kept: local });
  asked.open -= 1;
  if (asked.open) return;
  sending.delete(field);
  const now = cardOf(id);
  if (asked.accepted === asked.last || !shows(now, asked.shown)) return;
  Object.assign(now, asked.kept);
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
    first: 1,
    instant,
    side: "bottom-end",
    groups: [{ items: PRIORITIES.map((each) => ({ label: each.label(), icon: glyph(each.id), on: each.id === now, run: () => change(card.id, { priority: each.id }, { priority: each.id, priorityBy: "hand" }, update) })) }],
  });
}

function typeGlyph(type) {
  return h(`span.type-mark.${type}`, {}, svg(typeMarkup(type), 16, 16, 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"'));
}

function retype(card, anchor, update) {
  const now = typeOf(card);
  toggleMenu({
    anchor,
    label: t("Change type…"),
    side: "bottom-end",
    groups: [{ items: TYPES.map((each) => ({ label: each.label(), icon: typeGlyph(each.id), on: each.id === now, run: () => change(card.id, { taskType: each.id }, { taskType: each.id, taskTypeBy: "hand" }, update) })) }],
  });
}

function typeProp(card, update) {
  const said = typeSaid(card);
  const mark = typeGlyph(typeOf(card));
  if (!mayOn(card).drive) return h("span.card-prop.card-type.still", { "data-tip": said, "data-side": "top", role: "img", "aria-label": said }, mark);
  const element = h("button.card-prop.card-type", { type: "button", "aria-label": said, "aria-haspopup": "dialog", "aria-expanded": "false", "data-tip": said, "data-side": "top", draggable: "false", onclick: () => retype(card, element, update) }, mark);
  return element;
}

function priorityProp(card, update) {
  const level = priorityOf(card);
  const label = prioritySaid(card);
  const mark = level ? glyph(level) : null;
  if (!mayOn(card).drive) return h("span.card-prop.card-prio.still", level ? { "data-tip": label, "data-side": "top", role: "img", "aria-label": label } : {}, mark);
  const element = h("button.card-prop.card-prio", { type: "button", "aria-label": label, "aria-haspopup": "dialog", "aria-expanded": "false", "data-tip": priorityTip(card), "data-keys": "P", "data-side": "top", draggable: "false", onclick: () => prioritize(card, element, false, update) }, mark);
  openers.set(element, (instant) => prioritize(card, element, instant, update));
  return element;
}

export function cardProps(card, update) {
  return [typeProp(card, update), priorityProp(card, update)];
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
