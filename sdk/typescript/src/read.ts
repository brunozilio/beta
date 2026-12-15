import { BetaflowError } from "./errors";
import type { Json, JsonObject } from "./types";

export function isObject(value: unknown): value is JsonObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function object(value: unknown, what: string): JsonObject {
  if (!isObject(value)) throw new BetaflowError(`${what} is not an object`);
  return value;
}

export function text(value: unknown, what: string): string {
  if (typeof value !== "string") throw new BetaflowError(`${what} is not text`);
  return value;
}

export function name(value: unknown, what: string): string {
  const given = text(value, what);
  if (given.length === 0 || given.length > 1024 || /\p{Cc}/u.test(given)) {
    throw new BetaflowError(`${what} must be 1 to 1024 printable characters`);
  }
  return given;
}

export function whole(value: unknown, what: string): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) {
    throw new BetaflowError(`${what} is not a whole number`);
  }
  return value;
}

export function wholeOrNull(value: unknown, what: string): number | null {
  return value === null || value === undefined ? null : whole(value, what);
}

export function list(value: unknown, what: string): Json[] {
  if (!Array.isArray(value)) throw new BetaflowError(`${what} is not a list`);
  return value as Json[];
}

export function json(value: unknown, what: string): Json {
  if (value === undefined) return null;
  let written: string | undefined;
  try {
    written = JSON.stringify(value);
  } catch {
    written = undefined;
  }
  if (written === undefined) throw new BetaflowError(`${what} is not a value JSON can hold`);
  return JSON.parse(written) as Json;
}
