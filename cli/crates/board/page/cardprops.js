import { h } from "./dom.js";
import { api, attempt, card as cardOf, state } from "./app.js";
import { avatar } from "./avatar.js";
import { brand, LOGO } from "./brand.js";
import { AGENT, isAgent, PRIORITIES, priorityMarkup, priorityName, priorityOf, priorityTip, shownPerson, teamOf } from "./cardview.js";
import { toggleMenu } from "./menu.js";
import { typing } from "./rail.js";
import { t } from "./words.js";

const NOBODY = '<circle cx="9" cy="9" r="7.3" stroke-dasharray="2.4 2.4"/><circle cx="9" cy="7.4" r="2" fill="currentColor" stroke="none"/><path d="M5.6 12.6c.7-1.4 1.9-2.1 3.4-2.1s2.7.7 3.4 2.1"/>';
const KEYS = { a: "who", p: "prio" };

const openers = new WeakMap();

function svg(markup, size, view, paint) {
  const span = document.createElement("span");
  span.innerHTML = `<svg width="${size}" height="${size}" viewBox="0 0 ${view} ${view}" ${paint} aria-hidden="true">${markup}</svg>`;
  return span.firstElementChild;
}

export function face(person, size = "") {
  if (!person) return h(`span.card-face.none${size}`, {}, svg(NOBODY, size ? 18 : 22, 18, 'fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"'));
  if (isAgent(person)) return h(`span.card-face.agent${size}`, { "aria-hidden": "true" }, h("img", { src: LOGO, alt: "", draggable: "false" }));
  return avatar(person, { tag: `span.card-face${size}`, people: state.people });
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

function assign(card, anchor, instant, update) {
  const now = card.assignee || null;
  const pick = (each) => {
    const on = Boolean(now) && (each.id ? now.id === each.id : !now.id && now.name === each.name);
    const body = each.id ? each.id : { name: each.name };
    return { label: each.name, icon: face(each, ".small"), on, run: () => on || change(card.id, { assignee: body }, { assignee: { id: each.id, name: each.name } }, update) };
  };
  const team = teamOf(now, state);
  toggleMenu({
    anchor,
    label: t("Assign to…"),
    placeholder: t("Assign to…"),
    search: true,
    keycap: "A",
    numbers: true,
    instant,
    side: "bottom-end",
    groups: [
      { items: [{ label: t("No assignee"), icon: face(null, ".small"), on: !now, run: () => now && change(card.id, { assignee: "" }, { assignee: null }, update) }] },
      { label: t("Agents"), items: [pick({ id: AGENT, name: brand.title })] },
      ...(team.length ? [{ label: t("Team members"), items: team.map(pick) }] : []),
    ],
  });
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
  const { person, assigned } = shownPerson(card);
  const named = assigned ? person.name : t("No assignee");
  const owned = !assigned && person ? `, ${t("Task of {}", person.name)}` : "";
  const prioLabel = t("Priority: {}", priorityName(level));
  const whoLabel = `${t("Assignee: {}", named)}${owned}`;
  if (!state.may.drive) {
    return [
      h("span.card-prop.card-prio.still", { "data-tip": prioLabel, "data-side": "top", role: "img", "aria-label": prioLabel }, glyph(level)),
      h("span.card-prop.card-who.still", { "data-tip": person ? (assigned ? named : t("Task of {}", person.name)) : named, "data-side": "top", role: "img", "aria-label": whoLabel }, face(person)),
    ];
  }
  const button = (kind, label, tip, key, open, inner) => {
    const element = h(`button.card-prop.card-${kind}`, { type: "button", "aria-label": label, "aria-haspopup": "dialog", "aria-expanded": "false", "data-tip": tip, "data-keys": key, "data-side": "top", draggable: "false", onclick: () => open(card, element, false, update) }, inner);
    openers.set(element, (instant) => open(card, element, instant, update));
    return element;
  };
  return [button("prio", prioLabel, priorityTip(card), "P", prioritize, glyph(level)), button("who", whoLabel, t("Assign"), "A", assign, face(person))];
}

export function watchCardKeys(columns) {
  let near = "";
  const over = (event) => (near = event.target.closest?.(".card")?.dataset.id || "");
  const out = () => (near = "");
  const key = (event) => {
    const kind = KEYS[event.key];
    if (!kind || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target) || !state.may.drive) return;
    const held = document.activeElement?.closest?.(".columns .card");
    const found = held || (near && columns.querySelector(`.card[data-id="${CSS.escape(near)}"]`));
    const button = found?.querySelector(`button.card-${kind}`);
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
