import { BetaflowError } from "../errors";
import { isObject } from "../read";
import type { Entry, Json } from "../types";

export function entries(value: unknown, what: string, after = 0): Entry[] {
  if (!Array.isArray(value)) throw new BetaflowError(`${what} is not a list of entries`);
  return value.map((entry: Json, at) => {
    if (!isObject(entry) || !isObject(entry.event) || typeof entry.event.type !== "string") {
      throw new BetaflowError(`${what}[${at}] is not an entry with an event`);
    }
    if (entry.seq !== after + at + 1) {
      throw new BetaflowError(`${what}[${at}] has the sequence ${String(entry.seq)} where ${after + at + 1} belongs; entries run 1, 2, 3... without gaps`);
    }
    if (typeof entry.at !== "number" || !Number.isSafeInteger(entry.at)) throw new BetaflowError(`${what}[${at}] has no time`);
    return entry as unknown as Entry;
  });
}

export function expected(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) {
    throw new BetaflowError("the expected end of the journal is not a whole number");
  }
  return value;
}

export function runId(value: unknown): string {
  if (typeof value !== "string" || value.length === 0 || value.length > 256 || /\p{Cc}/u.test(value)) {
    throw new BetaflowError("a run id is 1 to 256 printable characters");
  }
  return value;
}

export function copied<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}
