import { mayOn, open, state } from "./app.js";
import { STAGES } from "./cardview.js";
import { h, icon, replace } from "./dom.js";
import { busySaid, frontable, lineOf, pausedIn, placeShort, stepped } from "./lanes.js";
import { pageHead, repaint, savedMark } from "./setkit.js";
import { pauseButton, toFront } from "./waitline.js";
import { workersOf } from "./workers.js";
import { t } from "./words.js";

const LANES = STAGES.filter(({ id }) => ["planning", "working"].includes(id));
const STATES = {
  "": () => [t("Running|queue"), t("The next one starts when there is room")],
  hand: () => [t("Paused|queue"), t("Only what already runs goes on")],
  update: () => [t("Paused by the update"), t("It resumes by itself after the update")],
};

const line = (lead, small, ...rest) => h("li.set-item", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, lead), h("small", {}, small)), rest));
const part = (name, body) => h("section", { "aria-label": name }, h("h2.set-part", {}, name), body);

export function mountQueue(box, ctx) {
  const saved = savedMark();
  const standing = h("ul.set-list");
  const limits = h("ul.set-list");
  const waiting = h("ul.set-list");
  const drawn = () => JSON.stringify([state.lanes, lineOf(state.cards).map((card) => [card.id, card.title, card.lane])]);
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
    const next = stepped(limit, by);
    const name = by < 0 ? t("Fewer tasks") : t("More tasks");
    return h("button.icon-btn", { type: "button", "aria-label": name, disabled: next === (limit || 0), "data-keep": `${lane}:${by}`, onclick: () => change(lane, next) }, icon(by < 0 ? "minus" : "plus"));
  }

  function limited({ id, name }) {
    const lane = state.lanes?.[id] || {};
    const { limit = null } = lane;
    return line(name(), busySaid(lane), h("div.sv-step", { role: "group", "aria-label": name() }, step(id, limit, -1), h("output", {}, limit ? String(limit) : t("No limit")), step(id, limit, 1)));
  }

  function stands(stage) {
    const paused = pausedIn(state.lanes, stage.id);
    return line(stage.name(), STATES[paused]().join(" · "), pauseButton(`button.btn${paused ? ".solid" : ""}`, stage, paint));
  }

  function waits(card) {
    const stage = LANES.find(({ id }) => id === card.lane.name)?.name() || "";
    const front = frontable(card) && mayOn(card).drive && state.lanes?.paused !== "update";
    return h(
      "li.set-item",
      {},
      h(
        "div.set-line",
        {},
        h("button.set-two.qu-open", { type: "button", "data-keep": `open:${card.id}`, onclick: () => open({ name: "card", id: card.id }) }, h("strong", {}, card.title), h("small", {}, [stage, placeShort({ ...card, lane: { ...card.lane, paused: false } })].filter(Boolean).join(" · "))),
        front ? h("button.btn.ghost", { type: "button", "data-keep": `front:${card.id}`, onclick: () => toFront(card.id) }, icon("arrowUp"), t("Move to front")) : null,
      ),
    );
  }

  function paint() {
    shown = drawn();
    const cards = lineOf(state.cards);
    repaint(standing, () => replace(standing, state.lanes?.paused === "update" ? line(...STATES.update()) : LANES.map(stands)));
    repaint(limits, () => replace(limits, LANES.filter(({ id }) => id === "planning" || workersOf(state.lanes).length < 2).map(limited)));
    repaint(waiting, () => replace(waiting, cards.length ? cards.map(waits) : h("li.set-item.qu-none", {}, t("No tasks waiting"))));
  }

  paint();
  replace(box, pageHead(t("Queue|page"), ctx.back, saved.element), part(t("State"), standing), part(t("At the same time"), limits), part(t("Waiting|queue"), waiting));
  return { update: () => shown !== drawn() && paint() };
}
