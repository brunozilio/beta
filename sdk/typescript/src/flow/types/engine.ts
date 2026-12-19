import type { Json } from "./json";
import type { Journal } from "./journal";
import type { Hook } from "./hooks";
import type { Carried, Outcome, Recovered, Started, Status } from "./outcome";
import type { Duration } from "./definition";
import type { LateStep } from "./step";
import type { Breakers, Telemetry } from "./telemetry";
import type { Workflow } from "./workflow";

/** How `createEngine` starts the engine. */
export interface EngineOptions {
  /** The `<name>-engine` program; else the `<NAME>_BINARY` variable, else the platform package, else `<name>-engine` on the `PATH`. */
  binary?: string;
  /** Where the engine keeps its log; `<NAME>_HOME` for it. */
  home?: string;
  /** Variables added to the engine's environment. */
  env?: Record<string, string>;
}

/** The engine's answer to `hello`. */
export interface Welcome {
  /** The run protocol it speaks. */
  protocol: number;
  /** The engine program's name, version and build. */
  engine: { name: string; version: string; build: string };
  /** Its home folder, where its log goes. */
  home: string;
}

/** A running engine program. */
export interface Engine {
  /** The engine process's id. */
  readonly pid: number | undefined;
  /** The engine's answer to `hello`, once a worker said it. */
  readonly welcome: Welcome | undefined;
  /** Says `hello` with the worker's hooks, telemetry and breakers, registers its workflows and answers the engine's calls; one worker per engine. */
  worker(options: WorkerOptions): Promise<Worker>;
  /** Closes the worker and stops the engine. */
  close(): Promise<void>;
}

/** What a worker brings. */
export interface WorkerOptions {
  /** The workflows it runs; the children their `sub` nodes name as workflows come with them. */
  workflows: Workflow[];
  /** Where runs are kept. */
  journal: Journal;
  /** Middleware, run in this order. */
  hooks?: Hook[];
  /** Where the engine posts spans and metrics. */
  telemetry?: Telemetry;
  /** Breakers' tallies kept by the channel; in the engine's memory otherwise. */
  breakers?: Breakers;
  /** Receives the engine's notes about a run: a hook's notes, a hook that failed, telemetry that was dropped, and a step that answered too late when there is no `onLate`. */
  onNote?: (run: string, note: string) => void;
  /**
   * Receives a step attempt whose answer came after the engine stopped waiting for it (its `grace` after cancelling it ran out):
   * the attempt was already recorded as failed and its answer was dropped, so whatever the step changed may need undoing by its key.
   * Without it, the worker tells `onNote` instead.
   */
  onLate?: (late: LateStep) => void;
  /** How long the engine waits for a cancelled step attempt to answer before it stops waiting: 10s by default, at most 10 minutes. */
  grace?: Duration;
}

/** Starting a run. */
export interface StartOptions {
  /** The run's id; a fresh UUID by default. Starting an id that already ran the same start resumes it. */
  id?: string;
  /** The workflow's version; the latest registered by default. */
  version?: number;
}

/** Runs workflows on an engine: answers its calls, and resumes parked runs when they wake. */
export interface Worker {
  /** Starts a run and carries it until it parks or ends. */
  start(workflow: string, input?: Json, options?: StartOptions): Promise<Started>;
  /**
   * Carries a run on: fires due timers, runs what is ready. While another call of this worker carries the run, it only asks that call to look again
   * and answers at once with a null outcome.
   */
  resume(run: string): Promise<Carried>;
  /**
   * Records a signal for a run and carries it on. It never waits behind another call on the same run: while one carries the run (a step of it may
   * be the one signalling), the signal is recorded, that call takes it, and this one answers at once with a null outcome.
   */
  signal(run: string, name: string, payload?: Json): Promise<Carried>;
  /**
   * Cancels a run: compensates its completed steps and ends it cancelled. While another call carries the run, the cancel is recorded, the run's step
   * attempts in flight are aborted (their `AbortSignal` fires and their answers are ignored), that call compensates, and this one answers at once
   * with a null outcome.
   */
  cancel(run: string, reason?: string): Promise<Carried>;
  /** Reads where a run stands without changing it. */
  query(run: string): Promise<Status>;
  /** Settles when the run ends, with how it ended; rejects at once for a run the journal does not hold and no call of this worker is starting. */
  result(run: string): Promise<Outcome>;
  /** Resumes every run the journal says is still open; used after a restart. */
  recover(): Promise<Recovered[]>;
  /** Clears the timers and aborts the steps in flight; the engine stays up. */
  close(): Promise<void>;
}
