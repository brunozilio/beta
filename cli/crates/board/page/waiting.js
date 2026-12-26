import { pendingAsk } from "./asking.js";
import { awaited, roundsOf } from "./made.js";
import { delivering, eventOf, passed, pullNext, readingNow, unopened } from "./pulls.js";
import { pendingDialog } from "./dialogs.js";
import { owns } from "./rights.js";

const DRIVEN = new Set(["worker", "result", "pull", "review", "failed", "merge", "close", "conflict", "checks"]);
const EARLY = 5;

function lastOf(items, kind) {
  for (let index = items.length - 1; index >= 0; index -= 1) if (items[index].kind === kind) return items[index];
  return null;
}

export function handStopped(card) {
  if (card.state !== "failed") return false;
  const last = (card.items || []).findLast((item) => ["error", "user", "verdict", "result"].includes(item.kind));
  return last?.kind !== "error";
}

export function waitsOf(card) {
  const waits = [];
  if (card.away) waits.push({ kind: "worker", key: `${card.id}:worker:${card.away.at}`, at: card.away.at });
  const ask = pendingAsk(card);
  if (ask && (ask.ask === "question" || ask.ask === "permission")) waits.push({ kind: ask.ask, key: `${card.id}:${ask.ask}:${ask.id}`, at: ask.at || card.updatedAt, ask });
  else if (card.planState === "pending" && card.state !== "running" && !pendingDialog(card)) {
    const plan = lastOf(card.items, "plan");
    waits.push({ kind: "plan", key: `${card.id}:plan:${plan?.id || "plan"}`, at: plan?.at || card.updatedAt, plan });
  }
  if (card.state === "failed" && !handStopped(card)) {
    const error = lastOf(card.items, "error");
    const last = error || card.items[card.items.length - 1];
    waits.push({ kind: "failed", key: `${card.id}:failed:${last?.id || "stopped"}`, at: last?.at || card.updatedAt, error });
  }
  const next = delivering(card) && card.state !== "failed" ? pullNext(card) : "";
  const calm = unopened(card) || passed(card) || readingNow(card) ? "" : "review";
  const kind = ["pending", "unknown", "busy", "reading", "opening"].includes(next) ? calm : next;
  const read = card.gate && kind === "review" && card.opinion?.id ? `:${card.opinion.id}` : "";
  if (awaited(card)) waits.push({ kind: "result", key: `${card.id}:result:${awaited(card)}-${roundsOf(card).at(-1)?.at || lastOf(card.items, "result")?.id}`, at: lastOf(card.items, "result")?.at || card.updatedAt });
  if (kind === "reopen") waits.push({ kind: "pull", key: `${card.id}:pull:${card.gate.print}`, at: card.updatedAt });
  if (kind === "review" || kind === "merge") waits.push({ kind, key: `${card.id}:${kind}:${card.pull?.number ?? card.gate.print}${read}`, at: card.updatedAt });
  if (kind === "close") waits.push({ kind, key: `${card.id}:close:${card.pull.number}`, at: card.updatedAt });
  if (kind === "conflict" || kind === "checks") {
    const event = eventOf(card, kind);
    waits.push({ kind, key: `${card.id}:${kind}:${event?.id || card.pull.number}`, at: event?.at || card.updatedAt, event });
  }
  return waits;
}

export function waitsOn(card, wait, { me, may }) {
  return owns(card, me) && Boolean(DRIVEN.has(wait.kind) ? may.drive : may.approve);
}

export function inboxOf(cards, { me, may, marks, now, asks = [] }) {
  const read = marks?.read || {};
  const until = marks?.snoozed || {};
  const waiting = new Map();
  for (const card of cards)
    for (const wait of waitsOf(card)) if (waitsOn(card, wait, { me, may })) waiting.set(wait.key, { ...wait, card, unread: !(wait.key in read) });
  for (const item of asks) waiting.set(item.key, { ...item, unread: !(item.key in read) });
  const all = [...waiting.values()];
  const open = all.filter((item) => !(until[item.key] > now)).sort((one, two) => two.at - one.at);
  const snoozed = all
    .filter((item) => until[item.key] > now)
    .map((item) => ({ ...item, until: until[item.key] }))
    .sort((one, two) => one.until - two.until || two.at - one.at);
  return { open, snoozed };
}

const HOUR = 3_600_000;
const NOON = 12;
const AFTERNOON = 14;

export function snoozeTimes(now) {
  const day = new Date(now);
  const later = new Date(day.getFullYear(), day.getMonth(), day.getDate(), AFTERNOON).getTime();
  const all = [
    { id: "hour", until: now + HOUR },
    { id: "afternoon", until: day.getHours() >= EARLY && day.getHours() < NOON ? later : 0 },
    { id: "tomorrow", until: snoozeUntil(now) },
  ];
  return all.filter((each) => each.until);
}

export function snoozeUntil(now) {
  const day = new Date(now);
  const days = day.getHours() < EARLY ? 0 : 1;
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() + days, 9).getTime();
}

export function nextOf(before, after, key) {
  const still = new Set(after.map((item) => item.key));
  if (still.has(key)) return key;
  const at = before.findIndex((item) => item.key === key);
  const near = at < 0 ? [] : [...before.slice(at + 1), ...before.slice(0, at).reverse()];
  return (near.find((item) => still.has(item.key)) || after[0])?.key || "";
}

export function moved(items, key, by) {
  if (!items.length) return null;
  const at = items.findIndex((item) => item.key === key);
  if (at < 0) return items[0].key;
  return items[Math.min(Math.max(at + by, 0), items.length - 1)].key;
}
