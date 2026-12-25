import { clockOf } from "./figures.js";
import { t } from "./words.js";

const MOST = 8;

export const workersOf = (lanes) => lanes?.workers || [];

export function crewOf(lanes) {
  const online = workersOf(lanes).filter((each) => each.online);
  const sum = (part) => online.reduce((total, each) => total + part(each), 0);
  return { limit: online.some((each) => !each.limit) ? null : sum((each) => each.limit), busy: sum((each) => each.busy || 0) };
}

export const roomOf = (lanes) => workersOf(lanes).reduce((total, each) => total + (each.limit || MOST), 0) || MOST;

export function stepped(limit, by, most = MOST) {
  const at = Math.min(limit || most + 1, most + 1);
  const next = Math.max(1, Math.min(most + 1, at + by));
  return next > most ? 0 : next;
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
  if (card.lane?.full) return t("Waiting for disk space");
  if (card.lane?.paused) return t("Waiting for the queue");
  const place = placeOf(card);
  return place ? t("In the queue, #{}", place) : t("In the queue");
}

export function placeShort(card, now = Date.now()) {
  const place = placeOf(card);
  const plain = place && !laterOf(card, now) && !card.lane.full && !card.lane.paused;
  return plain ? t("#{} in the queue", place) : placeSaid(card, now);
}

export function whyWaits(card, lanes, now = Date.now()) {
  if (!queued(card) || laterOf(card, now) || card.lane.full) return "";
  if (lanes?.paused === "update") return t("Queue paused by the update");
  if (card.lane.paused) return t("Queue paused");
  const said = ({ limit, busy }) => (limit && busy >= limit ? t("Waiting for room: {} of {} in use", busy, limit) : "");
  return said(lanes?.[card.lane.name] || {}) || said(crewOf(lanes));
}

export function frontable(card) {
  return queued(card) && placeOf(card) > 1;
}

export function lineOf(cards) {
  return cards.filter(queued).sort((one, two) => placeOf(one) - placeOf(two) || (one.lane.at || 0) - (two.lane.at || 0));
}

export function pausedIn(lanes, lane) {
  if (lanes?.paused === "update") return "update";
  return lanes?.[lane]?.paused ? "hand" : "";
}

export function pausedSaid(lanes, lane) {
  return { hand: t("Queue paused"), update: t("Queue paused by the update") }[pausedIn(lanes, lane)] || t("In the queue");
}

export function lined(cards) {
  const first = cards.findIndex(queued);
  return first < 0 ? { free: cards, line: [] } : { free: cards.slice(0, first), line: cards.slice(first) };
}
