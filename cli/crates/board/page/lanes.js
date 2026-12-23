import { clockOf } from "./figures.js";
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

export function laterOf(card, now) {
  const after = card.lane?.after || 0;
  return after > now ? after : 0;
}

export function resumed(card) {
  const last = (card.items || []).findLast((item) => ["user", "verdict", "result"].includes(item.kind) || (item.kind === "note" && item.about === "restart"));
  return card.state === "running" && last?.about === "restart";
}

export function placeSaid(card, now = Date.now()) {
  const later = laterOf(card, now);
  if (later) return t("Resumes at {}", clockOf(later));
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
