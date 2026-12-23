import { api, attempt, open, state, toast } from "./app.js";
import { askModel } from "./askmodel.js";
import { reportOf } from "./failing.js";
import { lastPicked } from "./lastmodels.js";
import { lastMode } from "./modes.js";
import { t } from "./words.js";

let sending = false;

export async function investigate(card) {
  if (sending) return;
  sending = true;
  const picked = lastPicked(state.picked, state);
  const ready = Boolean(picked.model) && picked.model !== card.model;
  const model = picked.model || card.model;
  const made = await attempt(() => api("POST", "/api/cards", { ...reportOf(card, { model: card.model, version: state.version }), project: card.project || "", model, effort: picked.effort || state.effort, tiers: ready ? picked.tiers : {}, buildMode: lastMode(), start: ready }));
  sending = false;
  if (!made) return;
  if (!state.cards.some((each) => each.id === made.id)) state.cards.unshift(made);
  if (ready) return toast(t("Task created"), { action: { label: t("Open"), run: () => open({ name: "card", id: made.id }) } });
  open({ name: "card", id: made.id });
  askModel(made.id, () => attempt(() => api("POST", `/api/cards/${made.id}/start`)));
}
