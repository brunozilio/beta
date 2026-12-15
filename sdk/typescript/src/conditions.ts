import { BetaflowError } from "./errors";
import type { Condition, Json, Operator } from "./types";

const ROOTS = ["input", "steps", "signals"];

export function statePath(path: string): string {
  const parts = typeof path === "string" ? path.split(".") : [];
  if (!ROOTS.includes(parts[0] ?? "") || parts.some((part) => part.length === 0)) {
    throw new BetaflowError(
      `the path ${JSON.stringify(path)} is not a state path; start it with input, steps or signals and separate its parts with dots, as in steps.charge.status`,
    );
  }
  return path;
}

function compare(op: Operator) {
  return (path: string, value: Json): Condition => ({ path: statePath(path), op, value });
}

export const eq = compare("eq");
export const ne = compare("ne");
export const lt = compare("lt");
export const le = compare("le");
export const gt = compare("gt");
export const ge = compare("ge");
export const contains = compare("contains");

export function isIn(path: string, values: Json[]): Condition {
  if (!Array.isArray(values)) throw new BetaflowError(`isIn(${JSON.stringify(path)}) takes a list of values`);
  return { path: statePath(path), op: "in", value: values };
}

export function exists(path: string): Condition {
  return { path: statePath(path), op: "exists" };
}

function joined(kind: string, conditions: Condition[]): Condition[] {
  if (conditions.length === 0) throw new BetaflowError(`${kind}() needs at least one condition`);
  return conditions;
}

export function all(...conditions: Condition[]): Condition {
  return { all: joined("all", conditions) };
}

export function any(...conditions: Condition[]): Condition {
  return { any: joined("any", conditions) };
}

export function not(condition: Condition): Condition {
  return { not: condition };
}
