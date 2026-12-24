import { queued } from "./lanes.js";
import { made } from "./made.js";
import { finishing, fixingOf } from "./pulls.js";
import { many, t } from "./words.js";

export function agentBusy(card) {
  if (card?.state === "running") return t("Wait for the agent to finish");
  if (card?.state === "waiting") return t("Answer the agent first");
  return (card?.state === "idle" && !queued(card) && fixingOf(card)) || finishing(card) ? t("Wait for the agent to finish") : "";
}

export function stops(card, column) {
  return Boolean(agentBusy(card)) && ["done", "backlog"].includes(column);
}

export function moving(card, column) {
  return stops(card, column) ? { column, stop: true } : { column };
}

export function removing(card) {
  return agentBusy(card) ? { stop: true } : {};
}

export function removeSure(card) {
  const busy = Boolean(agentBusy(card));
  const lines = card.pull || made(card) ? 0 : (card.added || 0) + (card.removed || 0);
  if (lines && busy) return many("Click again: stops the agent, loses {} line", "Click again: stops the agent, loses {} lines", lines);
  if (lines) return many("Click again: loses {} line", "Click again: loses {} lines", lines);
  return busy ? t("Click again: stops the agent, deletes") : t("Click again to delete");
}
