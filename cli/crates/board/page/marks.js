import { api, attempt, render, state } from "./app.js";
import { asksIn } from "./toolasks.js";
import { inboxOf } from "./waiting.js";

const kept = { marks: null, me: "", asking: null };

function took(marks) {
  if (!marks) return;
  kept.me = marks.id || "";
  kept.marks = { read: marks.read || {}, snoozed: marks.snoozed || {} };
  render();
}

export function fetchMarks() {
  kept.asking ||= api("GET", "/api/inbox")
    .then(took)
    .catch(() => null)
    .finally(() => (kept.asking = null));
  return kept.asking;
}

export function inboxNow(now = Date.now()) {
  if (!kept.marks) {
    fetchMarks();
    return { open: [], snoozed: [], ready: false };
  }
  return { ...inboxOf(state.cards, { me: kept.me, may: state.may, marks: kept.marks, now, asks: asksIn(state.allowed, state.may) }), ready: true };
}

export function markRead(keys) {
  const fresh = keys.filter((key) => kept.marks && !(key in kept.marks.read));
  if (!fresh.length) return;
  for (const key of fresh) kept.marks.read[key] = Date.now();
  render();
  api("POST", "/api/inbox/read", { keys: fresh }).then(took, () => null);
}

export async function snooze(key, until) {
  const done = await attempt(() => api("POST", "/api/inbox/snooze", { key, until }));
  took(done);
  return Boolean(done);
}

export function inboxIcon() {
  const holder = document.createElement("span");
  holder.innerHTML = '<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 13.5l2.2-7.1A2 2 0 0 1 8.1 5h7.8a2 2 0 0 1 1.9 1.4l2.2 7.1V18a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18z"/><path d="M4 13.5h4.5l1 2h5l1-2H20"/></svg>';
  return holder.firstElementChild;
}

window.addEventListener("focus", () => fetchMarks());
document.addEventListener("visibilitychange", () => document.visibilityState === "visible" && fetchMarks());
