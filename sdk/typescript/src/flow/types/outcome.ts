import type { Json } from "./json";

/** Why a step, a child or a run failed. */
export interface Failure {
  /** What went wrong. */
  message: string;
  /** True when trying again cannot help; such a failure is not retried. */
  fatal?: boolean;
  /** A name for the kind of failure: `error` by default; the engine's own are `blocked`, `breaker`, `timeout`, `cancelled` and `depth`. */
  kind?: string;
}

/** How a call left a run. */
export type Outcome =
  | { /** The run ended well. */ status: "completed"; /** What the last node gave. */ output: Json }
  | { /** The run failed, after compensating. */ status: "failed"; /** Why. */ failure: Failure }
  | { /** The run was cancelled, after compensating. */ status: "cancelled" }
  | {
      /** The run waits for a timer or a signal. */
      status: "parked";
      /** When the earliest timer is due, in ms since 1970; null when only signals are awaited. */
      wake: number | null;
      /** The signals the run waits for. */
      signals: string[];
    };

/** A run call's answer. */
export interface Started {
  /** The run's id. */
  run: string;
  /** How the call left the run. */
  outcome: Outcome;
}

/** The answer of `resume`, `signal` and `cancel`. */
export interface Carried {
  /** The run's id. */
  run: string;
  /** How the call left the run; null when another call of the worker was carrying the run on, whose answer (and `result`) gives the outcome. */
  outcome: Outcome | null;
}

/** What a token waits for. */
export type Waiting =
  | { /** Ready to move, or running a step, or waiting at a join. */ type: "ready" | "step" | "join" }
  | { /** Waiting for a timer. */ type: "timer"; /** When it is due, in ms since 1970. */ at: number }
  | { /** Waiting for a signal. */ type: "signal"; /** Its name. */ name: string }
  | { /** Waiting for a child run. */ type: "child"; /** The child's run id. */ run: string };

/** Where a run's flow stands at one node. */
export interface Token {
  /** The node. */
  node: string;
  /** Its visit, counted from 1. */
  visit: number;
  /** The current attempt, 0 before the first. */
  attempt: number;
  /** What it waits for. */
  waiting: Waiting;
}

/** The phase of a run. */
export type Phase = "running" | "parked" | "compensating" | "completed" | "failed" | "cancelled";

/** A run as its journal says, from `query`. */
export interface Status {
  /** The run's id. */
  run: string;
  /** The workflow it runs. */
  workflow: string;
  /** The version it runs. */
  version: number;
  /** Its phase. */
  phase: Phase;
  /** Its state: the input, each step's last output and each signal's last payload. */
  state: State;
  /** Where its flow stands. */
  tokens: Token[];
  /** The transitions it made. */
  transitions: number;
}

/** A run's state, which conditions and steps read. */
export interface State {
  /** The run's input. */
  input: Json;
  /** Each step's last output, by node id. */
  steps: { [node: string]: Json };
  /**
   * The payload each signal wait took, by name, null included; a wait that timed out removes its name, so `exists("signals.<name>")` tells a
   * signal that came (even with a null payload) from a timeout.
   */
  signals: { [name: string]: Json };
}

/** A run recovered by `recover`: its outcome, or why it could not go on. */
export interface Recovered {
  /** The run's id. */
  run: string;
  /** How the resume left it, when it went through and no other call was carrying it. */
  outcome?: Outcome;
  /** What went wrong, when it did not. */
  error?: string;
}
