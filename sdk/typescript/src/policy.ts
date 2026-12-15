import { duration } from "./duration";
import { BetaflowError } from "./errors";
import type { Duration, PolicyJson, PolicyOptions, RetryJson, RetryOptions } from "./types";

function retry(given: RetryOptions, what: string): RetryJson {
  const written: RetryJson = {};
  if (given.maxAttempts !== undefined) {
    if (!Number.isSafeInteger(given.maxAttempts) || given.maxAttempts < 1) {
      throw new BetaflowError(`${what}.retry.maxAttempts must be a whole number from 1, the first attempt included`);
    }
    written.max_attempts = given.maxAttempts;
  }
  if (given.initial !== undefined) written.initial = duration(given.initial, `${what}.retry.initial`);
  if (given.factor !== undefined) written.factor = given.factor;
  if (given.max !== undefined) written.max = duration(given.max, `${what}.retry.max`);
  if (given.jitter !== undefined) written.jitter = given.jitter;
  return written;
}

function bound(given: Duration, what: string): number {
  const ms = duration(given, what);
  if (ms === 0) throw new BetaflowError(`${what} must be longer than 0 ms; leave it out to set no bound`);
  return ms;
}

export function policy(given: PolicyOptions, what: string): PolicyJson | undefined {
  const written: PolicyJson = {};
  if (given.retry !== undefined) written.retry = retry(given.retry, what);
  if (given.startToCloseTimeout !== undefined) written.start_to_close = bound(given.startToCloseTimeout, `${what}.startToCloseTimeout`);
  if (given.scheduleToCloseTimeout !== undefined) {
    written.schedule_to_close = bound(given.scheduleToCloseTimeout, `${what}.scheduleToCloseTimeout`);
  }
  if (given.breaker !== undefined) {
    const { key, failures, cooldown } = given.breaker;
    if (typeof key !== "string" || key.length === 0) throw new BetaflowError(`${what}.breaker.key must name the breaker`);
    if (!Number.isSafeInteger(failures) || failures < 1) {
      throw new BetaflowError(`${what}.breaker.failures must be a whole number from 1, the failures in a row that open it`);
    }
    written.breaker = { key, failures, cooldown: duration(cooldown, `${what}.breaker.cooldown`) };
  }
  return Object.keys(written).length === 0 ? undefined : written;
}
