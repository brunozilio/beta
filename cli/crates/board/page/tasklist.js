import { h, icon, ago, replace } from "./dom.js";
import { state } from "./app.js";
import { rowGlyph } from "./cardglyph.js";
import { viewOf } from "./cardview.js";
import { fold, folded } from "./folds.js";
import { groupsOf } from "./groups.js";
import { tasked } from "./layout.js";
import { visible } from "./rail.js";
import { ofSquad } from "./squad.js";
import { t } from "./words.js";

function heldIn(list) {
  const at = document.activeElement;
  return at && list.contains(at) ? { id: at.dataset.id || "", group: at.dataset.group || "" } : null;
}

function regain(list, { id, group }, groups) {
  const home = group || groups.find((each) => each.cards.some((card) => card.id === id))?.id;
  const row = id && list.querySelector(`[data-id="${CSS.escape(id)}"]`);
  (row || list.querySelector(`[data-group="${home}"]`))?.focus({ preventScroll: true });
}

export function createTaskList(go) {
  const search = (text) => {
    state.search = text;
    update();
  };
  const field = h("input", {
    placeholder: t("Search tasks"),
    "aria-label": t("Search tasks"),
    spellcheck: "false",
    autocomplete: "off",
    oninput: () => search(field.value),
    onkeydown: (event) => event.key === "Escape" && field.value && (event.stopPropagation(), search("")),
  });
  const list = h("div.side-rows");
  const element = h("section.side-tasks", { "aria-label": t("Tasks") }, h("label.side-search", {}, icon("search"), field), list);

  function row(card, who, opened) {
    const on = opened.includes(card.id);
    const view = viewOf(card, who);
    const title = [card.key, card.title, view.why, ago(card.updatedAt)].filter(Boolean).join(" · ");
    return h(
      `button.side-row${on ? ".on" : ""}`,
      { type: "button", "data-id": card.id, onclick: () => go({ name: "card", id: card.id }), title, "aria-current": on && state.view.id === card.id ? "page" : null },
      rowGlyph(card, view),
      h("span.name", {}, card.title),
    );
  }

  function group({ id, name, cards }, who, opened) {
    const count = h("span.side-tally", {}, String(cards.length));
    if (state.search.trim()) return h("section", { "aria-label": name }, h("h2.side-group", {}, name, count), cards.map((card) => row(card, who, opened)));
    const kept = `tasks:${id}`;
    const shut = folded(kept);
    const turn = () => {
      fold(kept, !shut);
      update();
    };
    const head = h("button.side-group", { type: "button", "data-group": id, "aria-expanded": String(!shut), onclick: turn }, name, count, icon(shut ? "right" : "down"));
    const rows = shut ? cards.filter((card) => opened.includes(card.id)) : cards;
    return h("section", { "aria-label": name }, h("h2", {}, head), rows.map((card) => row(card, who, opened)));
  }

  function update() {
    if (field.value !== state.search) field.value = state.search;
    const mine = ofSquad(state.cards, state);
    const who = { me: state.me.id, may: state.may };
    const opened = state.view.name === "card" ? tasked(state.view).panes.map((pane) => pane.id) : [];
    const groups = groupsOf(visible(mine, state.search), who);
    const held = heldIn(list);
    replace(list, groups.length ? groups.map((each) => group(each, who, opened)) : h("div.side-empty", {}, mine.length ? t("No matches") : t("No tasks yet")));
    if (held) regain(list, held, groups);
  }

  return { element, update };
}
