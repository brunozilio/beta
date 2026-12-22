import { api, attempt, card as cardOf, open, state, toast } from "./app.js";
import { brand } from "./brand.js";
import { briefSettled } from "./brief.js";
import { pullTitle } from "./cardview.js";
import { hasRepos } from "./dock.js";
import { deliverBlocked } from "./reviewfiles.js";
import { t } from "./words.js";

export async function startTask(id) {
  await briefSettled(id);
  await attempt(() => api("POST", `/api/cards/${id}/start`));
}

function copyCommand(id) {
  navigator.clipboard?.writeText(`cd '${cardOf(id).worktree}' && ${brand.name}`).then(() => toast(t("Command copied")));
}

async function done(id) {
  await attempt(() => api("POST", `/api/cards/${id}/move`, { column: "done" }));
}

async function deliver(id) {
  const delivered = await attempt(() => api("POST", `/api/cards/${id}/deliver`));
  if (delivered?.pull) toast(t("Pull request #{} opened", delivered.pull.number));
}

async function remove(id) {
  if (!window.confirm(t("Delete “{}”? Unpushed work is lost.", cardOf(id).title))) return;
  if (await attempt(() => api("DELETE", `/api/cards/${id}`))) open({ name: "board" });
}

export function taskActions(id, start = () => startTask(id)) {
  const card = cardOf(id);
  if (!card) return [];
  const { drive } = state.may;
  const reach = [];
  if (card.link) reach.push({ label: t("Open issue"), note: card.key, icon: "external", run: () => window.open(card.link, "_blank") });
  if (card.pull) reach.push({ label: t("Pull request #{}", card.pull.number), note: pullTitle(card.pull), icon: card.pull.state === "MERGED" ? "merged" : "pull", run: () => window.open(card.pull.url, "_blank") });
  if (card.worktree) reach.push({ label: t("Copy terminal command"), note: t("Open this worktree in a terminal"), icon: "terminal", run: () => copyCommand(id) });
  const act = [];
  if (drive && card.column === "backlog" && card.state !== "running" && card.project) act.push({ label: t("Start planning"), icon: "play", run: start });
  if (drive && card.worktree && hasRepos(card) && !card.pull && !deliverBlocked(card, state.may)) act.push({ label: t("Open pull request"), note: t("Push the branch"), icon: "pull", run: () => deliver(id) });
  if (drive && card.column !== "done") act.push({ label: t("Move to done"), icon: "check", run: () => done(id) });
  const end = drive ? [{ label: t("Delete task"), icon: "trash", run: () => remove(id) }] : [];
  return [{ items: reach }, { items: act }, { items: end }].filter((group) => group.items.length);
}
