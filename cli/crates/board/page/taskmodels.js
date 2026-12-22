import { api, attempt, card as cardOf, render, state } from "./app.js";

export function choicesOf(card) {
  return { models: state.models, model: card?.model || state.model, effort: card?.effort || state.effort, tiers: card?.tiers || {}, shared: state.tiers, base: { model: state.model, effort: state.effort } };
}

export function chooseModels(id, fields) {
  const card = cardOf(id);
  if (!card) return;
  Object.assign(card, fields);
  render();
  attempt(() => api("PATCH", `/api/cards/${id}`, fields));
}
