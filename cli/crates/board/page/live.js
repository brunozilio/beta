const SETTLE = 700;
const LEAST = 2500;
const MOST = 30000;
const SHARE = 10;
const BEAT = 15000;
const STILL = new Set(["Read", "Grep", "Glob", "WebSearch", "WebFetch", "RepoMap", "ServiceMap", "TodoWrite", "Skill", "ExitPlanMode"]);

const mayChange = (item) => item.kind === "agent" || (item.kind === "tool" && !STILL.has(item.name));

export function stampOf(card) {
  const items = card.items || [];
  const done = items.filter((item) => mayChange(item) && item.status !== "running").length;
  return `${done}:${Number(card.added) || 0}:${Number(card.removed) || 0}`;
}

export const mayChangeNow = (card) => card?.state === "running" && (card.items || []).some((item) => mayChange(item) && item.status === "running");

export function createLive({ card, load, hidden = () => document.hidden, now = Date.now, later = setTimeout, cancel = clearTimeout }) {
  let seen = null;
  let timer = 0;
  let due = 0;
  let free = 0;
  let busy = false;
  let again = false;
  let on = true;

  function plan(wait) {
    const at = Math.max(now() + wait, free);
    if (timer && due <= at) return;
    cancel(timer);
    due = at;
    timer = later(read, at - now());
  }

  function touch() {
    if (busy) again = true;
    else plan(SETTLE);
  }

  async function read() {
    timer = 0;
    if (hidden()) return void (seen = null);
    const from = now();
    busy = true;
    again = false;
    await load();
    busy = false;
    if (!on) return;
    free = now() + Math.min(MOST, Math.max(LEAST, (now() - from) * SHARE));
    if (again) plan(SETTLE);
    else beat();
  }

  function beat() {
    if (!timer && !busy && mayChangeNow(card())) plan(BEAT);
  }

  function heard(first = false) {
    on = true;
    const stamp = stampOf(card());
    if (seen !== stamp && !(first && seen === null)) touch();
    seen = stamp;
    beat();
  }

  function stop() {
    cancel(timer);
    timer = 0;
    seen = null;
    on = false;
  }

  return { heard, stop };
}
