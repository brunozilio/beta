import { BetaflowError } from "./errors";
import { hooked } from "./hooked";
import { entries, expected, runId } from "./journals/entries";
import type { Asked, Peer } from "./peer";
import { name, object, whole, wholeOrNull } from "./read";
import { stepCall, type Steps } from "./stepping";
import type { Breakers, Hook, Journal, Json, StepFunction, Tally } from "./types";

export interface Served {
  peer: Peer;
  journal: Journal;
  hooks: Hook[];
  breakers: Breakers | undefined;
  steps: Steps;
  traced: boolean;
  find(workflow: string, version: number, node: string): StepFunction | undefined;
}

function tally(value: unknown, what: string): Tally {
  const given = object(value, what);
  return { failures: whole(given.failures, `${what}.failures`), opened: wholeOrNull(given.opened, `${what}.opened`) };
}

async function journaled(served: Served, method: string, params: Json): Promise<Json> {
  const given = object(params, `${method}'s params`);
  const run = runId(given.run);
  if (method === "journal.read") {
    return entries(await served.journal.read(run), `the journal of ${run}`) as unknown as Json;
  }
  const end = expected(given.expected);
  await served.journal.append(run, end, entries(given.entries, "journal.append's entries", end));
  return null;
}

async function breaker(served: Served, method: string, params: Json): Promise<Json> {
  const given = object(params, `${method}'s params`);
  const key = name(given.key, `${method}'s key`);
  if (served.breakers === undefined) throw new BetaflowError("this worker keeps no breakers; the engine keeps them unless the worker is given breakers");
  if (method === "breaker.get") return tally(await served.breakers.get(key), `the tally of ${key}`) as unknown as Json;
  await served.breakers.put(key, tally(given.tally, "breaker.put's tally"));
  return null;
}

export async function serve(served: Served, asked: Asked): Promise<Json> {
  switch (asked.method) {
    case "journal.read":
    case "journal.append":
      return journaled(served, asked.method, asked.params);
    case "step.run": {
      const call = stepCall(asked.params);
      return served.steps.run(asked.id, call, served.find(call.workflow, call.version, call.node));
    }
    case "hook.run":
      return hooked(served.hooks, asked.id, asked.params, served.peer, served.traced);
    case "breaker.get":
    case "breaker.put":
      return breaker(served, asked.method, asked.params);
    default:
      throw new BetaflowError(`${asked.method.slice(0, 64)} is not something this worker answers`);
  }
}
