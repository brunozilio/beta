import { api, attempt, card as cardOf, mayOn, open, toast } from "./app.js";
import { brand } from "./brand.js";
import { briefSettled } from "./brief.js";
import { askModel } from "./askmodel.js";
import { STAGES, droppable, pullTitle, resumable } from "./cardview.js";
import { retry } from "./inboxitem.js";
import { hasRepos } from "./dock.js";
import { approvable, made } from "./made.js";
import { openPull } from "./mergeway.js";
import { agentBusy, moving, removeSure, removing, stops } from "./stopping.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const LATE = 400;

async function slowly(said, work) {
  let gone = null;
  const timer = setTimeout(() => (gone = toast(said, { stays: true })), LATE);
  try {
    return await work();
  } finally {
    clearTimeout(timer);
    gone?.();
  }
}

export async function startTask(id) {
  await briefSettled(id);
  if (!cardOf(id)?.model) return askModel(id, () => startTask(id));
  await slowly(t("Starting…"), () => attempt(() => api("POST", `/api/cards/${id}/start`)));
}

export async function done(id) {
  await slowly(t("Moving…"), () => attempt(() => api("POST", `/api/cards/${id}/move`, moving(cardOf(id), "done"))));
}

async function moveTask(id, column) {
  if (column === "planning" && cardOf(id)?.column === "backlog") return startTask(id);
  await slowly(t("Moving…"), () => attempt(() => api("POST", `/api/cards/${id}/move`, moving(cardOf(id), column))));
}

async function remove(id) {
  const wanted = removing(cardOf(id));
  if (await slowly(t("Deleting…"), () => attempt(() => api("DELETE", `/api/cards/${id}`, wanted)))) open({ name: "board" });
}

export function taskActions(id, start = () => startTask(id)) {
  const card = cardOf(id);
  if (!card) return [];
  const { drive } = mayOn(card);
  const reach = [];
  if (card.link) reach.push({ label: t("Open issue"), note: card.key, icon: "external", run: () => window.open(card.link, "_blank") });
  if (card.pull) reach.push({ label: t("Pull request #{}", card.pull.number), note: pullTitle(card.pull), icon: card.pull.state === "MERGED" ? "merged" : "pull", run: () => window.open(card.pull.url, "_blank") });
  const act = [];
  if (drive && resumable(card)) act.push({ label: t("Resume"), icon: "play", run: () => retry({ card }) });
  if (drive && card.column === "backlog" && card.state !== "running" && card.project) act.push({ label: t("Start planning"), icon: "play", run: start });
  if (drive && !made(card) && card.worktree && hasRepos(card) && !card.pull && !agentBusy(card)) act.push({ label: t("Open pull request"), note: t("Push the branch"), icon: "pull", run: () => openPull(id) });
  if (drive && card.column !== "done") act.push({ label: approvable(card) ? t("Approve") : t("Move to done"), icon: "check", sure: stops(card, "done") ? t("Click again: stops the agent") : "", run: () => done(id) });
  const spots = STAGES.filter(({ id: column }) => column !== "done" && droppable(card, column, { drive })).map(({ id: column, stage, name }) => ({ label: name(), icon: stageMark(stage), sure: stops(card, column) ? t("Click again: stops the agent") : "", run: () => moveTask(id, column) }));
  const end = drive ? [{ label: t("Delete task"), icon: "trash", sure: removeSure(card), run: () => remove(id) }] : [];
  return [{ items: reach }, { items: act }, { label: t("Move to"), items: spots }, { items: end }].filter((group) => group.items.length);
}
