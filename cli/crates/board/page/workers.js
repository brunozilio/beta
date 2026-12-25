import { api, attempt } from "./app.js";
import { t } from "./words.js";

const CENTRAL = "server";

export const workersOf = (lanes) => lanes?.workers || [];

export const nameOf = (worker) => (worker.id === CENTRAL ? t("Central server") : worker.name);

export function placeOf(card, lanes) {
  const id = card?.place?.id || CENTRAL;
  const found = workersOf(lanes).find((each) => each.id === id);
  return found ? nameOf(found) : card?.place?.name || t("Central server");
}

export function movesTo(id, worker) {
  return attempt(() => api("PATCH", `/api/cards/${id}`, { worker }));
}
