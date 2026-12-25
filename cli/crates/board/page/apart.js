import { pendingAsk } from "./asking.js";
import { within } from "./permitted.js";

const LINGER = 4000;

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

const stands = (each, now) => each.running || (each.ended > 0 && Math.abs(now - each.ended) < LINGER);

export function apartOf(card, { now = Date.now() } = {}) {
  if (!card || card.column === "done") return [];
  return allOf(card).filter((each) => stands(each, now)).sort((a, b) => Number(b.waits) - Number(a.waits) || a.at - b.at);
}
