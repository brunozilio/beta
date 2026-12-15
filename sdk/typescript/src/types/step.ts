import type { Json } from "./json";
import type { State } from "./outcome";

/** What a step function is given besides its input. */
export interface StepContext {
  /** The run's id. */
  runId: string;
  /** The workflow. */
  workflow: string;
  /** Its version. */
  version: number;
  /** The step's node id. */
  node: string;
  /** The node's visit, new each time a cycle comes back to it. */
  visit: number;
  /** The attempt, counted from 1. */
  attempt: number;
  /** The same for the same run, node, visit and attempt, on every replay; pass it to the APIs the step calls. */
  idempotencyKey: string;
  /** The run's state when the attempt was scheduled. */
  state: State;
  /** The attempt's time limit in ms, or null. */
  timeout: number | null;
  /** Aborted when the engine cancels the attempt (its timeout passed, or the run was cancelled while it ran) or the worker closes. */
  signal: AbortSignal;
  /** The attempt span's trace id, empty without telemetry. */
  traceId: string;
  /** The attempt span's id, empty without telemetry. */
  spanId: string;
  /** Runs `work` inside a span of the channel's own, filed under the attempt's span; without telemetry it only runs `work`. */
  span<T>(name: string, attributes: Record<string, Json>, work: () => T | Promise<T>): Promise<T>;
}

/** A step: the channel's function the engine asks to run. Throwing fails the attempt; throwing a `FatalError` fails it for good. */
export type StepFunction = (input: Json, context: StepContext) => Json | void | Promise<Json | void>;

/** Step functions by node id. */
export type StepFunctions = Record<string, StepFunction>;

/** A step attempt whose answer came after the engine stopped waiting for it. */
export interface LateStep {
  /** The run's id. */
  run: string;
  /** The step's node id. */
  node: string;
  /** The node's visit. */
  visit: number;
  /** The attempt. */
  attempt: number;
  /** The attempt's idempotency key. */
  key: string;
}
