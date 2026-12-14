import type { ModelCall, Spend, Spent } from "./types";

function empty(part: string): Spent {
  return { part, calls: 0, input: 0, output: 0, cache_read: 0, cache_write: 0, took_ms: 0, credits: null, cost: null };
}

function add(spent: Spent, call: ModelCall): void {
  spent.calls += 1;
  spent.input += call.input ?? 0;
  spent.output += call.output ?? 0;
  spent.cache_read += call.cache_read ?? 0;
  spent.cache_write += call.cache_write ?? 0;
  spent.took_ms += call.took ?? 0;
  if (call.credits !== undefined) spent.credits = (spent.credits ?? 0) + call.credits;
  if (call.cost !== undefined) spent.cost = (spent.cost ?? 0) + call.cost;
}

function grouped(calls: ModelCall[], key: (call: ModelCall) => string): Spent[] {
  const groups = new Map<string, Spent>();
  for (const call of calls) {
    const name = key(call);
    const spent = groups.get(name) ?? empty(name);
    add(spent, call);
    groups.set(name, spent);
  }
  return [...groups.values()];
}

export function tally(calls: ModelCall[]): Spend {
  const total = empty("total");
  calls.forEach((call) => add(total, call));
  return { total, byPart: grouped(calls, (call) => call.part), byModel: grouped(calls, (call) => call.model) };
}
