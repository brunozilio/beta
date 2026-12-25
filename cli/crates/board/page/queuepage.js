import { state } from "./app.js";
import { STAGES } from "./cardview.js";
import { h, icon, replace } from "./dom.js";
import { pausedIn, roomOf, stepped } from "./lanes.js";
import { pageHead, repaint, savedMark } from "./setkit.js";
import { pauseQueue } from "./waitline.js";
import { t } from "./words.js";

const LANES = STAGES.filter(({ id }) => ["planning", "working", "review"].includes(id));

export function mountQueue(box, ctx) {
  const saved = savedMark();
  const list = h("ul.set-list");
  const drawn = () => JSON.stringify(state.lanes);
  let sending = false;
  let shown = "";

  async function change(lane, limit) {
    if (sending) return;
    sending = true;
    const told = await ctx.ask("PUT", "/api/server", { lane, limit });
    sending = false;
    if (told) {
      state.lanes = told.lanes;
      saved.say();
    }
    paint();
  }

  function step(lane, limit, by) {
    const next = stepped(limit, by, roomOf(state.lanes));
    const name = by < 0 ? t("Fewer tasks") : t("More tasks");
    return h("button.icon-btn", { type: "button", "aria-label": name, disabled: next === (limit || 0), "data-keep": `${lane}:${by}`, onclick: () => change(lane, next) }, icon(by < 0 ? "minus" : "plus"));
  }

  function pause({ id, name }, paused) {
    const label = paused ? t("Resume the queue") : t("Pause the queue");
    const press = async () => (await pauseQueue(id, !paused)) && paint();
    return h("button.icon-btn.qu-pause", { type: "button", "aria-label": `${name()}: ${label}`, "aria-pressed": String(Boolean(paused)), "data-tip": label, "data-keep": `pause:${id}`, disabled: paused === "update", onclick: press }, icon(paused ? "play" : "pause"));
  }

  function row(stage) {
    const { limit = null } = state.lanes?.[stage.id] || {};
    const paused = pausedIn(state.lanes, stage.id);
    return h(
      "li.set-item",
      {},
      h(
        "div.set-line",
        {},
        h("span.set-two", {}, h("strong", {}, stage.name(), paused ? h("span.set-badge", {}, paused === "update" ? t("Paused by the update") : t("Paused|queue")) : null)),
        h("div.sv-step", { role: "group", "aria-label": stage.name() }, step(stage.id, limit, -1), h("output", {}, limit ? String(limit) : t("No limit")), step(stage.id, limit, 1)),
        pause(stage, paused),
      ),
    );
  }

  function paint() {
    shown = drawn();
    repaint(list, () => replace(list, LANES.map(row)));
  }

  paint();
  replace(box, pageHead(t("Queue|page"), ctx.back, saved.element), h("section", { "aria-label": t("At the same time") }, h("h2.set-part", {}, t("At the same time")), list));
  return { update: () => shown !== drawn() && paint() };
}
