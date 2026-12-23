import { api, attempt, card as cardOf, render, state } from "./app.js";

export function choicesOf(card) {
  return { models: state.models, smalls: state.smalls, model: card?.model || "", effort: card?.effort || state.effort, tiers: card?.tiers || {} };
}

export function chooseModels(id, fields) {
  const card = cardOf(id);
  if (!card) return;
  Object.assign(card, fields);
  render();
  return attempt(() => api("PATCH", `/api/cards/${id}`, fields));
}
