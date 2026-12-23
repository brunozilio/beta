import { state } from "./app.js";
import { h, icon, replace } from "./dom.js";
import { stepped } from "./lanes.js";
import { pageHead, repaint, savedMark } from "./setkit.js";
import { usagePart } from "./usage.js";
import { t } from "./words.js";

const LANES = [
  { id: "planning", name: () => t("Plan|stage") },
  { id: "working", name: () => t("Build") },
];

export function limits({ ask, saved }) {
  const body = h("ul.set-list");
  let sending = false;

  async function change(lane, limit) {
    if (sending) return;
    sending = true;
    const told = await ask("PUT", "/api/server", { lane, limit });
    sending = false;
    if (told) {
      state.lanes = told.lanes;
      saved.say();
    }
    paint();
  }

  function step(lane, limit, by) {
    const next = stepped(limit, by);
    const name = by < 0 ? t("Fewer tasks") : t("More tasks");
    return h("button.icon-btn", { type: "button", "aria-label": name, disabled: next === (limit || 0), "data-keep": `${lane}:${by}`, onclick: () => change(lane, next) }, icon(by < 0 ? "minus" : "plus"));
  }

  function row({ id, name }) {
    const { limit = null, busy = 0 } = state.lanes?.[id] || {};
    return h("li.set-item", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, name()), h("small", {}, t("{} now", busy))), h("div.sv-step", { role: "group", "aria-label": name() }, step(id, limit, -1), h("output", {}, limit ? String(limit) : t("No limit")), step(id, limit, 1))));
  }

  function paint() {
    repaint(body, () => replace(body, LANES.map(row)));
  }

  paint();
  return { element: body, paint };
}

export function mountServer(box, ctx) {
  const saved = savedMark();
  const lanes = limits({ ask: ctx.ask, saved });
  const usage = usagePart({ api: ctx.api });
  const drawn = () => JSON.stringify(state.lanes);
  let shown = drawn();
  replace(box, pageHead(t("Server"), ctx.back, saved.element), h("section", { "aria-label": t("Tasks at the same time") }, h("h2.set-part", {}, t("Tasks at the same time")), lanes.element), usage.element);
  return {
    destroy: usage.destroy,
    update: () => {
      if (shown === drawn()) return;
      shown = drawn();
      lanes.paint();
    },
  };
}
