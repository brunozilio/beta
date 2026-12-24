import { lasted } from "./summary.js";
import { t } from "./words.js";

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const BRIEF = MINUTE;
const RECENT = 30 * DAY;
const ENOUGH = 5;
const TIMES = 2;
const PAST = 30 * MINUTE;
const LAST = "done";
export const KEPT = 20;

export function staysOf(card) {
  return Array.isArray(card.stays) ? card.stays.filter((stay) => stay && Number.isFinite(stay.at)) : [];
}

export function middle(sorted) {
  const half = sorted.length >> 1;
  return sorted.length % 2 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2;
}

export function usualOf(cards, now) {
  const spent = new Map();
  for (const stay of cards.flatMap(staysOf)) {
    const time = stay.left - stay.at;
    if (stay.column === LAST || !(time >= BRIEF) || now - stay.left > RECENT) continue;
    if (!spent.has(stay.column)) spent.set(stay.column, []);
    spent.get(stay.column).push(time);
  }
  const enough = [...spent].filter(([, times]) => times.length >= ENOUGH);
  return new Map(enough.map(([column, times]) => [column, middle(times.sort((one, two) => one - two))]));
}

export function sinceOf(card) {
  const stay = staysOf(card).at(-1);
  return stay && stay.column === card.column && stay.left === undefined ? stay.at : null;
}

function reopened(stays, from, column, now) {
  const [before, open] = stays.slice(-2);
  if (!open || !(now - open.at < BRIEF) || open.column !== from || before.column !== column || before.left !== open.at) return null;
  const { left: _left, ...rest } = before;
  return [...stays.slice(0, -2), rest];
}

function closed(stays, from, now) {
  const last = stays.at(-1);
  if (!last || last.left !== undefined) return stays;
  return last.column === from ? [...stays.slice(0, -1), { ...last, left: now }] : stays.slice(0, -1);
}

function bounded(stays) {
  if (stays.length <= KEPT) return stays;
  return stays[0].column === LAST ? [stays[0], ...stays.slice(1 - KEPT)] : stays.slice(-KEPT);
}

export function movedStays(card, column, now) {
  const stays = staysOf(card);
  if (card.column === column) return stays;
  return reopened(stays, card.column, column, now) ?? bounded([...closed(stays, card.column, now), { column, at: now }]);
}

const placedAt = (card) => sinceOf(card) ?? (Number(card.createdAt) || 0);

export function settled(cards) {
  return [...cards].sort((one, two) => placedAt(two) - placedAt(one) || String(one.id).localeCompare(String(two.id)));
}

function still(card, view) {
  if (view.needs) return true;
  const checking = card.pull?.state === "OPEN" && card.pull.checks === "pending";
  return card.state !== "waiting" && card.pull?.state !== "MERGED" && !checking;
}

export function lateOf(card, view, usual, now) {
  const typical = usual.get(card.column);
  const since = sinceOf(card);
  if (!typical || since === null || card.column === LAST || card.state === "running" || !still(card, view)) return null;
  const spent = now - since;
  return spent >= typical * TIMES && spent >= typical + PAST ? spent : null;
}

export function stayed(ms) {
  if (ms >= 2 * DAY) return t("{}d", Math.floor(ms / DAY));
  const minutes = Math.round(ms / MINUTE);
  if (minutes >= 600 || (minutes >= 60 && minutes % 60 === 0)) return t("{}h", Math.floor(minutes / 60));
  return lasted(ms);
}

export function lateFor(spent) {
  const hours = spent >= HOUR && spent < 2 * DAY;
  return hours ? t("{}h", Math.floor(spent / HOUR)) : stayed(spent);
}

export const lateSaid = (spent) => t("Idle for {}", lateFor(spent));
