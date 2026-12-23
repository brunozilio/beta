import { queued } from "./lanes.js";
import { finishing, fixingOf } from "./pulls.js";
import { t } from "./words.js";

export function agentBusy(card) {
  if (card?.state === "running") return t("Wait for the agent to finish");
  if (card?.state === "waiting") return t("Answer the agent first");
  return (card?.state === "idle" && !queued(card) && fixingOf(card)) || finishing(card) ? t("Wait for the agent to finish") : "";
}

export function moving(card, column) {
  if (!agentBusy(card) || !["done", "backlog"].includes(column)) return { column };
  return window.confirm(t("Stop the agent and move the task?")) ? { column, stop: true } : null;
}

export function removing(card) {
  if (!agentBusy(card)) return window.confirm(t("Delete “{}”? Unpushed work is lost.", card.title)) ? {} : null;
  return window.confirm(t("Stop the agent and delete “{}”? Unpushed work is lost.", card.title)) ? { stop: true } : null;
}
