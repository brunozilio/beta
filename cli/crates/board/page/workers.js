import { api, attempt, state } from "./app.js";
import { h, icon, replace } from "./dom.js";
import { toggleMenu } from "./menu.js";
import { t } from "./words.js";

const CENTRAL = "server";
const AUTO = "auto";

export const workersOf = (lanes) => lanes?.workers || [];

export const nameOf = (worker) => (worker.id === CENTRAL ? t("Central server") : worker.name);

export function placeOf(card, lanes) {
  const id = card?.place?.id || CENTRAL;
  const found = workersOf(lanes).find((each) => each.id === id);
  return found ? nameOf(found) : card?.place?.name || t("Central server");
}

export function roomSaid({ limit, busy, online }) {
  if (!online) return t("No connection");
  if (limit === null) return t("Free|worker");
  return limit > busy ? t("{} of {} tasks", busy, limit) : t("Full, waits in the queue");
}

export function chosenOf(card, lanes, wanted = "") {
  const id = card ? card.worker : wanted;
  return workersOf(lanes).some((each) => each.id === id) ? id : AUTO;
}

export function movesTo(id, worker) {
  return attempt(() => api("PATCH", `/api/cards/${id}`, { worker }));
}

export function choices(card, wanted, run) {
  const now = chosenOf(card, state.lanes, wanted);
  const auto = { label: t("Automatic"), side: "", on: now === AUTO, run: () => run(AUTO) };
  return [auto, ...workersOf(state.lanes).map((each) => ({ label: nameOf(each), side: roomSaid(each), on: now === each.id, run: () => run(each.id) }))];
}

export function createWorkerChip({ task, drives }) {
  let wanted = "";
  const button = h("button.wk-chip", { type: "button", "aria-haspopup": "dialog", "data-side": "top", onclick: pick });

  function choose(worker) {
    if (task()) return movesTo(task().id, worker);
    wanted = worker;
    paint();
  }

  function pick() {
    toggleMenu({ anchor: button, label: t("Where it runs"), side: "top-end", width: 300, groups: [{ items: choices(task(), wanted, choose) }] });
  }

  function paint() {
    const card = task();
    const now = chosenOf(card, state.lanes, wanted);
    const worker = workersOf(state.lanes).find((each) => each.id === now);
    const placed = card?.place || (card && card.column !== "backlog");
    const label = placed ? placeOf(card, state.lanes) : worker ? nameOf(worker) : t("Automatic");
    button.hidden = workersOf(state.lanes).length < 2 || !drives();
    button.setAttribute("aria-label", t("Runs on: {}", label));
    button.setAttribute("data-tip", t("Where it runs"));
    replace(button, icon("monitor"), h("span", {}, label));
  }

  return { button, paint, worker: () => chosenOf(null, state.lanes, wanted) };
}
