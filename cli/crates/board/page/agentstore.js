import { joinedWith, settledUpTo } from "./agentitems.js";
import { api } from "./app.js";

const held = new Map();
const keyOf = (id, thread) => `${id}/${thread}`;

export const agentKept = (id, thread) => held.get(keyOf(id, thread)) || null;

export async function loadAgent(id, thread) {
  const key = keyOf(id, thread);
  const before = held.get(key);
  const from = before ? before.first + settledUpTo(before.items) : 0;
  const found = await api("GET", `/api/cards/${id}/agent?${new URLSearchParams({ agent: thread, from: String(from) })}`).catch(() => null);
  if (!found) return null;
  const whole = before && before.record.at === found.at && before.record.gone === found.gone ? before : null;
  if (!whole && from > found.first) return held.delete(key), loadAgent(id, thread);
  const next = joinedWith(whole, found);
  held.set(key, next);
  return next;
}
