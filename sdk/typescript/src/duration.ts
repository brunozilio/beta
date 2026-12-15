import { BetaflowError } from "./errors";
import type { Duration } from "./types";

const UNITS: Record<string, number> = { ms: 1, s: 1_000, m: 60_000, h: 3_600_000, d: 86_400_000, w: 604_800_000 };
const PART = /(\d+(?:\.\d+)?)(ms|s|m|h|d|w)/g;
const WHOLE = /^(?:\d+(?:\.\d+)?(?:ms|s|m|h|d|w))+$/;

export function duration(given: Duration, what = "a duration"): number {
  if (typeof given === "number") {
    if (!Number.isSafeInteger(given) || given < 0) {
      throw new BetaflowError(`${what} is ${given}; give whole milliseconds from 0, or text such as "30s"`);
    }
    return given;
  }
  const compact = typeof given === "string" ? given.replace(/\s+/g, "") : "";
  if (!WHOLE.test(compact)) {
    throw new BetaflowError(`${what} is ${JSON.stringify(given)}; write it as milliseconds or as text such as "250ms", "30s", "5m", "2h", "7d" or "1h30m"`);
  }
  let total = 0;
  for (const [, amount, unit] of compact.matchAll(PART)) total += Number(amount) * UNITS[unit];
  const rounded = Math.round(total);
  if (!Number.isSafeInteger(rounded)) throw new BetaflowError(`${what} ${JSON.stringify(given)} is too long`);
  return rounded;
}
