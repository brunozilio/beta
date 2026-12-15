import type { Json } from "./json";
import type { Journal } from "./journal";
import type { Hook } from "./hooks";
import type { Outcome, Recovered, Started, Status } from "./outcome";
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
  /** Receives the engine's notes about a run: a hook's notes, a hook that failed, telemetry that was dropped. */
  onNote?: (run: string, note: string) => void;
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
  /** Carries a run on: fires due timers, runs what is ready. */
  resume(run: string): Promise<Started>;
  /** Sends a signal to a run and carries it on. */
  signal(run: string, name: string, payload?: Json): Promise<Started>;
  /** Cancels a run: compensates its completed steps and ends it cancelled. */
  cancel(run: string, reason?: string): Promise<Started>;
  /** Reads where a run stands without changing it. */
  query(run: string): Promise<Status>;
  /** Settles when the run ends, with how it ended. */
  result(run: string): Promise<Outcome>;
  /** Resumes every run the journal says is still open; used after a restart. */
  recover(): Promise<Recovered[]>;
  /** Clears the timers and aborts the steps in flight; the engine stays up. */
  close(): Promise<void>;
}
