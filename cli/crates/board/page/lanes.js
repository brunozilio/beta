import { t } from "./words.js";

const MOST = 8;

export function stepped(limit, by) {
  const at = limit || MOST + 1;
  const next = Math.max(1, Math.min(MOST + 1, at + by));
  return next > MOST ? 0 : next;
}

export function queued(card) {
  return Boolean(card?.lane);
}

export function placeOf(card) {
  return card.lane?.place || 0;
}

export function placeSaid(card) {
  const place = placeOf(card);
  return place ? t("In the queue, #{}", place) : t("In the queue");
}

export function fullOf(lanes, column) {
  const lane = lanes?.[column];
  return lane?.limit ? t("{} of {}", lane.busy, lane.limit) : "";
}

export function lined(cards) {
  const first = cards.findIndex(queued);
  return first < 0 ? { free: cards, line: [] } : { free: cards.slice(0, first), line: cards.slice(first) };
}
