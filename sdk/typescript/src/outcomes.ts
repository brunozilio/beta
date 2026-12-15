import { BetaflowError } from "./errors";
import { isObject, list, name, object, text, whole, wholeOrNull } from "./read";
import type { Carried, Entry, Failure, Json, Outcome, Started, Status } from "./types";

export function failure(value: unknown, what: string): Failure {
  const given = object(value, what);
  const read: Failure = { message: text(given.message, `${what}.message`) };
  if (given.fatal !== undefined && given.fatal !== null) {
    if (typeof given.fatal !== "boolean") throw new BetaflowError(`${what}.fatal is not true or false`);
    read.fatal = given.fatal;
  }
  if (given.kind !== undefined && given.kind !== null) read.kind = name(given.kind, `${what}.kind`);
  return read;
}

export function outcome(value: unknown, what = "the outcome"): Outcome {
  const given = object(value, what);
  switch (given.status) {
    case "completed":
      return { status: "completed", output: given.output ?? null };
    case "failed":
      return { status: "failed", failure: failure(given.failure, `${what}.failure`) };
    case "cancelled":
      return { status: "cancelled" };
    case "parked":
      return {
        status: "parked",
        wake: wholeOrNull(given.wake, `${what}.wake`),
        signals: list(given.signals ?? [], `${what}.signals`).map((signal, at) => name(signal, `${what}.signals[${at}]`)),
      };
    default:
      throw new BetaflowError(`${what} has no status the SDK knows; update the SDK to match the engine`);
  }
}

export function started(value: Json): Started {
  const given = object(value, "the engine's answer");
  return { run: name(given.run, "the answer's run"), outcome: outcome(given.outcome) };
}

export function carried(value: Json): Carried {
  const given = object(value, "the engine's answer");
  const run = name(given.run, "the answer's run");
  return { run, outcome: given.outcome === null || given.outcome === undefined ? null : outcome(given.outcome) };
}

export function status(value: Json): Status {
  const given = object(value, "the run's status");
  name(given.run, "the status's run");
  name(given.workflow, "the status's workflow");
  whole(given.version, "the status's version");
  text(given.phase, "the status's phase");
  object(given.state, "the status's state");
  list(given.tokens, "the status's tokens").forEach((token, at) => object(token, `the status's tokens[${at}]`));
  whole(given.transitions, "the status's transitions");
  return given as unknown as Status;
}

export function ending(entries: Entry[]): Outcome | null {
  for (const entry of entries) {
    const event = entry.event;
    if (event.type === "WorkflowCompleted") return { status: "completed", output: event.output ?? null };
    if (event.type === "WorkflowFailed") return { status: "failed", failure: event.failure };
    if (event.type === "WorkflowCancelled") return { status: "cancelled" };
  }
  return null;
}

export function ended(entries: Entry[]): boolean {
  return entries.some((entry) => isObject(entry.event) && ["WorkflowCompleted", "WorkflowFailed", "WorkflowCancelled"].includes(entry.event.type));
}
