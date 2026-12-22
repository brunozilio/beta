import { pendingAsk } from "./asking.js";
import { within } from "./permitted.js";

export const LINGER = 4000;
const SEEN = "board.apart";
const MOST = 100;

export const clock = (ms) => {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor(seconds / 60) % 60;
  const tail = String(seconds % 60).padStart(2, "0");
  return hours ? `${hours}:${String(minutes).padStart(2, "0")}:${tail}` : `${minutes}:${tail}`;
};

export const jobsKept = (card) => (Array.isArray(card?.jobs) ? card.jobs : []);

export const jobOf = (card, id) => jobsKept(card).findLast((job) => job.id === id) || null;

export const ranFor = (each, now) => (Number(each.ended) || now) - (Number(each.at) || now);

export function jobName(job, root) {
  return (job.name || within(job.command, root)).trim().split("\n")[0] || job.id;
}

function entryOf(card, job) {
  const root = card.worktree || card.repo || "";
  return {
    key: `${card.id}:${job.id}:${job.at}`,
    part: { kind: "job", id: job.id },
    name: jobName(job, root),
    whole: job.name || within(job.command, root).trim(),
    at: Number(job.at) || 0,
    ended: Number(job.ended) || 0,
    running: job.state === "running",
    failed: job.state === "ended" && Number(job.exit) > 0 && !job.quiet,
    waits: false,
  };
}

function agentEntry(card, item) {
  const running = item.status === "running";
  return {
    key: `${card.id}:${item.call}:${item.at}`,
    part: { kind: "agent", id: item.call },
    name: item.label || item.call,
    whole: item.label || item.call,
    at: Number(item.at) || 0,
    ended: Number(item.ended) || 0,
    running,
    failed: item.status === "failed" && !item.stopped,
    waits: running && Boolean(pendingAsk(card, item.call)),
  };
}

function agentsOf(card) {
  const last = new Map();
  for (const item of card.items || []) if (item.kind === "agent" && item.own && item.call) last.set(item.call, item);
  return [...last.values()].map((item) => agentEntry(card, item));
}

export const partEntry = (card, part) => (card && part ? allOf(card).findLast((each) => each.part.kind === part.kind && each.part.id === part.id) || null : null);

const allOf = (card) => [...jobsKept(card).map((job) => entryOf(card, job)), ...agentsOf(card)];

const stands = (each, seen, now) => each.running || (each.failed && !seen(each.key)) || now - each.ended < LINGER;

export function apartOf(card, { seen = () => false, now = Date.now() } = {}) {
  if (!card || card.column === "done") return [];
  const all = allOf(card);
  const first = (each) => (each.waits ? 0 : each.failed ? 1 : 2);
  return all.filter((each) => stands(each, seen, now)).sort((a, b) => first(a) - first(b) || a.at - b.at);
}

function read(store) {
  try {
    const kept = JSON.parse(store.getItem(SEEN) || "[]");
    return Array.isArray(kept) ? kept : [];
  } catch {
    return [];
  }
}

export function seenIn(store) {
  return {
    has: (key) => read(store).includes(key),
    add: (key) => store.setItem(SEEN, JSON.stringify([key, ...read(store).filter((each) => each !== key)].slice(0, MOST))),
  };
}
