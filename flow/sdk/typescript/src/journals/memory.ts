import { ConflictError } from "../errors";
import { ended } from "../outcomes";
import type { Entry, Journal } from "../types";
import { copied, entries, expected, runId } from "./entries";

export function memoryJournal(): Journal {
  const runs = new Map<string, Entry[]>();
  return {
    read: (run) => copied(runs.get(runId(run)) ?? []),
    append: (run, end, given) => {
      const held = runs.get(runId(run)) ?? [];
      if (held.length !== expected(end)) throw new ConflictError(`${run} ends at ${held.length}, not ${end}`);
      runs.set(run, [...held, ...copied(entries(given, "the entries to append", end))]);
    },
    open: () => [...runs.entries()].filter(([, held]) => !ended(held)).map(([run]) => run),
  };
}
