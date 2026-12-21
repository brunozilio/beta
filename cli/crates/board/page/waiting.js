import { pendingAsk } from "./asking.js";
import { isAgent } from "./cardview.js";
import { pendingDialog } from "./dialogs.js";

const HOUR = 60 * 60 * 1000;
const DAY = 24 * HOUR;
const RECENT = 7 * DAY;
const SETTLED = 12;
const EARLY = 5;

function lastOf(items, kind) {
  for (let index = items.length - 1; index >= 0; index -= 1) if (items[index].kind === kind) return items[index];
  return null;
}

export function responsible(card) {
  const assigned = isAgent(card.assignee) ? "" : card.assignee?.id;
  return assigned || card.owner?.id || "";
}

export function answersAll(may) {
  return Boolean(may.approve && !may.drive);
}

export function waitsOf(card) {
  const waits = [];
  const ask = pendingAsk(card);
  if (ask && (ask.ask === "question" || ask.ask === "permission")) waits.push({ kind: ask.ask, key: `${card.id}:${ask.ask}:${ask.id}`, at: ask.at || card.updatedAt, ask });
  else if (card.planState === "pending" && card.state !== "running" && !pendingDialog(card)) {
    const plan = lastOf(card.items, "plan");
    waits.push({ kind: "plan", key: `${card.id}:plan:${plan?.id || "plan"}`, at: plan?.at || card.updatedAt, plan });
  }
  if (card.state === "failed") {
    const error = lastOf(card.items, "error");
    const last = error || card.items[card.items.length - 1];
    waits.push({ kind: "failed", key: `${card.id}:failed:${last?.id || "stopped"}`, at: last?.at || card.updatedAt, error });
  }
  if (card.column === "review" && card.pull?.state === "OPEN" && card.state !== "failed") waits.push({ kind: "review", key: `${card.id}:review:${card.pull.number}`, at: card.updatedAt });
  return waits;
}

export function waitsOn(card, wait, { me, may }) {
  const whose = responsible(card);
  const mine = Boolean(me) && (whose === me || !whose);
  if (wait.kind === "review" || wait.kind === "failed") return Boolean(may.drive) && mine;
  return answersAll(may) || (Boolean(may.approve) && mine);
}

function settled(card, kind, marker) {
  if (kind === "question" || kind === "permission") {
    const item = card.items.find((each) => each.id === marker);
    return item?.status === "expired" ? "unanswered" : "answered";
  }
  if (kind === "plan") return card.planState === "accepted" ? "accepted" : "settled";
  if (kind === "review") return card.pull?.state === "MERGED" ? "merged" : card.pull?.state === "CLOSED" ? "closed" : "moved";
  return "recovered";
}

function earlier(cards, waiting, read, now) {
  const found = [];
  for (const [key, at] of Object.entries(read)) {
    if (waiting.has(key) || now - at > RECENT) continue;
    const [id, kind, ...rest] = key.split(":");
    const card = cards.find((each) => each.id === id);
    if (!card) continue;
    found.push({ key, card, kind, at, done: settled(card, kind, rest.join(":")) });
  }
  return found;
}

export function inboxOf(cards, { me, may, marks, now }) {
  const read = marks?.read || {};
  const snoozed = marks?.snoozed || {};
  const waiting = new Map();
  for (const card of cards)
    for (const wait of waitsOf(card)) if (waitsOn(card, wait, { me, may })) waiting.set(wait.key, { ...wait, card, unread: !(wait.key in read) });
  const all = [...waiting.values()];
  const open = all.filter((item) => !(snoozed[item.key] > now)).sort((one, two) => two.at - one.at);
  const resting = all.filter((item) => snoozed[item.key] > now).map((item) => ({ ...item, unread: false, done: "snoozed", until: snoozed[item.key] }));
  const recent = earlier(cards, waiting, read, now).sort((one, two) => two.at - one.at);
  return { open, done: [...resting, ...recent].slice(0, SETTLED) };
}

export function snoozeUntil(now) {
  const day = new Date(now);
  const days = day.getHours() < EARLY ? 0 : 1;
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() + days, 9).getTime();
}

export function moved(items, key, by) {
  if (!items.length) return null;
  const at = items.findIndex((item) => item.key === key);
  if (at < 0) return items[0].key;
  return items[Math.min(Math.max(at + by, 0), items.length - 1)].key;
}
