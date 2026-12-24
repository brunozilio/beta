import { h, icon, ago, replace } from "./dom.js";
import { state } from "./app.js";
import { rowGlyph } from "./cardglyph.js";
import { viewOf } from "./cardview.js";
import { fold, folded } from "./folds.js";
import { groupsOf } from "./groups.js";
import { ofSquad } from "./squad.js";
import { unfolding } from "./setkit.js";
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
  const list = h("div.side-rows");
  const element = h("section.side-tasks", { "aria-label": t("Tasks") }, list);

  function row(card, who, opened) {
    const on = card.id === opened;
    const view = viewOf(card, who);
    const more = [card.key, view.why, ago(card.updatedAt)].filter(Boolean).join(" · ");
    return h(
      `button.side-row${on ? ".on" : ""}`,
      { type: "button", "data-id": card.id, onclick: () => go({ name: "card", id: card.id }), "data-tip": more, "data-side": "right", "aria-current": on ? "page" : null },
      rowGlyph(card, view),
      h("span.name", {}, card.title),
    );
  }

  function group({ id, name, cards }, who, opened) {
    const count = h("span.side-tally", {}, String(cards.length));
    const kept = `tasks:${id}`;
    const shut = folded(kept);
    const rowsOf = () => list.querySelector(`[data-fold="${id}"]`);
    const turn = async () => {
      const going = shut ? null : unfolding(rowsOf(), false);
      if (going) await going;
      fold(kept, !shut);
      update();
      if (shut) unfolding(rowsOf());
    };
    const head = h("button.side-group", { type: "button", "data-group": id, "aria-expanded": String(!shut), onclick: turn }, name, count, icon(shut ? "right" : "down"));
    const rows = shut ? cards.filter((card) => card.id === opened) : cards;
    return h("section", { "aria-label": name }, h("h2", {}, head), h("div.side-fold", { "data-fold": id }, rows.map((card) => row(card, who, opened))));
  }

  function update() {
    const who = { me: state.me.id, may: state.may };
    const opened = state.view.name === "card" ? state.view.id : "";
    const groups = groupsOf(ofSquad(state.cards, state), who);
    const held = heldIn(list);
    replace(list, groups.map((each) => group(each, who, opened)));
    if (held) regain(list, held, groups);
  }

  return { element, update };
}
