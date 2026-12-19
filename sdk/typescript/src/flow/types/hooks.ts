import type { Json } from "./json";
import type { Failure, Outcome, State } from "./outcome";

/** The events a hook listens to. */
export type HookEventName = "RunStart" | "PreStep" | "PostStep" | "StepError" | "Transition" | "Parked" | "Resumed" | "RunEnd";

/** The state paths a transition added, removed and changed. */
export interface Diff {
  /** Paths that hold a value now and did not before. */
  added: string[];
  /** Paths that held a value before and do not now. */
  removed: string[];
  /** Paths whose value changed. */
  changed: string[];
}

/** What a hook is told. */
export type HookEvent =
  | { /** A run is starting; `update.input` replaces its input. */ type: "RunStart" /** The run's input. */; input: Json }
  | {
      /** A step attempt is about to run; `block` fails it, `update.input` replaces its input. */ type: "PreStep" /** The step's input. */;
      input: Json /** The run's state. */;
      state: State;
    }
  | { /** A step attempt gave an output; `update.output` replaces it before it is written. */ type: "PostStep" /** What it gave. */; output: Json }
  | { /** A step attempt failed; `update.failure` replaces the failure, for one to mark it fatal. */ type: "StepError" /** Why it failed. */; failure: Failure }
  | {
      /** The flow moved. */ type: "Transition" /** From this node. */;
      from: string /** To this one. */;
      to: string /** What changed in the state. */;
      diff: Diff;
    }
  | {
      /** The run parked. */ type: "Parked" /** When it wakes, in ms since 1970, or null. */;
      wake: number | null /** The signals it waits for. */;
      signals: string[];
    }
  | { /** A parked run was carried on. */ type: "Resumed" /** When, in ms since 1970. */; at: number }
  | { /** The run ended. */ type: "RunEnd" /** How. */; outcome: Outcome };

/** What a hook changes: one of the event's values. */
export type Update = { /** The new input. */ input: Json } | { /** The new output. */ output: Json } | { /** The new failure. */ failure: Failure };

/** A hook's answer; returning nothing changes nothing. */
export interface HookResult {
  /** Stops the later hooks; at `RunStart` it refuses the start and at `PreStep` it fails the attempt with this text. */
  block?: string;
  /** The event's new value, handed to the next hook and then to the engine. */
  update?: Update;
  /** Notes for a person or a log, each a `run.note`. */
  notes?: string[];
}

/** Where a hook fires. */
export interface HookContext {
  /** The run's id. */
  run: string;
  /** Its workflow. */
  workflow: string;
  /** Its version. */
  version: number;
  /** The step node, or null outside a step. */
  node: string | null;
  /** The node's visit. */
  visit: number;
  /** The step's attempt. */
  attempt: number;
  /** The current span's trace id, empty without telemetry. */
  traceId: string;
  /** The current span's id, empty without telemetry. */
  spanId: string;
  /** Runs `work` inside a span of the channel's own, filed under the current one; without telemetry it only runs `work`. */
  span<T>(name: string, attributes: Record<string, Json>, work: () => T | Promise<T>): Promise<T>;
}

/** Middleware the engine runs at a moment of a run. */
export interface Hook {
  /** The event it listens to. */
  event: HookEventName;
  /** Only at these step nodes; never at an event outside a step then. */
  steps?: string[];
  /** Answers the event. A hook that throws blocks at `PreStep` and is a note elsewhere. */
  run(event: HookEvent, context: HookContext): HookResult | void | Promise<HookResult | void>;
}
