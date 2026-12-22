const STARTED = /^(?:Started|Monitoring) (\w+)[ .]|\(job (\w+)\)/;
const STATE = /^(running|stopped|exited with status (-?\d+))(?:\n|$)/;
const NOTHING = "(no new output)";
const PRINTED = /\bexit(?:ed)?(?: with)?(?: code| status)?[ :=]*[1-9]\d*\s*$/i;
const tiedOf = new WeakMap();

const idOf = (item) => String(item.input?.task_id || item.input?.shell_id || "");

const starts = (item) => item.kind === "tool" && item.status === "done" && (item.name === "Monitor" || item.name.startsWith("Workflow") || (item.name === "Bash" && item.input?.run_in_background));

export function readOf(item) {
  const whole = String(item.output ?? "");
  const found = whole.match(STATE);
  const text = found ? whole.slice(found[0].length) : whole;
  return { state: found ? (found[2] === undefined ? found[1] : "exited") : "", exit: found?.[2] === undefined ? null : item.quiet ? 0 : Number(found[2]), text: text.trim() === NOTHING ? "" : text };
}

function told(job) {
  const reads = [...job.polls, job.stop].filter((item) => item && item.status !== "running").map(readOf);
  const last = reads.findLast((read) => read.state);
  const polling = job.polls.some((item) => item.status === "running");
  const text = reads.map((read) => read.text.replace(/\n+$/, "")).filter(Boolean).join("\n");
  return { state: last?.state || "", exit: last?.exit ?? null, text, polling, tests: [...job.polls].reverse().find((item) => item.tests)?.tests || null };
}

export function jobsOf(items) {
  if (tiedOf.has(items)) return tiedOf.get(items);
  const current = new Map();
  const byItem = new Map();
  for (const item of items) {
    if (item.kind !== "tool") continue;
    if (starts(item)) {
      const found = String(item.output ?? "").match(STARTED);
      if (!found) continue;
      const id = found[1] || found[2];
      const job = { id, start: item, polls: [], stop: null };
      current.set(id, job);
      byItem.set(item.id, job);
    } else if ((item.name === "TaskOutput" || item.name === "TaskStop") && item.status !== "failed" && idOf(item)) {
      const id = idOf(item);
      const job = current.get(id) || { id, start: null, polls: [], stop: null };
      current.set(id, job);
      byItem.set(item.id, job);
      if (item.name === "TaskStop") job.stop = item;
      else job.polls.push(item);
    }
  }
  for (const job of new Set(byItem.values())) Object.assign(job, told(job));
  for (const job of current.values()) job.last = true;
  tiedOf.set(items, byItem);
  return byItem;
}

export function knownBy(job, record) {
  if (!job?.last || !record) return job;
  const ended = record.state !== "running";
  if (!ended && job.state) return job;
  return { ...job, state: record.state === "ended" ? "exited" : record.state, exit: record.quiet ? 0 : (record.exit ?? null), text: job.text || record.tail || "", polling: job.polling && !ended };
}

export const jobKey = (job) => (job ? [job.state, job.exit, job.text, job.polling, JSON.stringify(job.tests), job.polls.map((item) => item.id).join(" ")].join("\u0000") : "");

export const printedExit = (line) => PRINTED.test(line);
