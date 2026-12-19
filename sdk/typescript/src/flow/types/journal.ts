import type { Json } from "./json";
import type { Failure } from "./outcome";

/** Where a node is: its id and its visit, counted from 1. */
interface At {
  /** The node's id. */
  node: string;
  /** The visit, new each time a cycle comes back to the node. */
  visit: number;
}

/** One fact of a run, as the engine writes it to the journal. */
export type JournalEvent =
  | {
      /** The run started. */
      type: "WorkflowStarted";
      /** The workflow. */
      name: string;
      /** Its version. */
      version: number;
      /** The run's input, after the `RunStart` hooks. */
      input: Json;
      /** The input as the start gave it, present only when a `RunStart` hook changed it; a repeated start is compared with it. */
      given?: { /** The input given. */ input: Json } | null;
    }
  | (At & {
      /** An attempt was scheduled. */ type: "StepScheduled" /** Counted from 1. */;
      attempt: number /** Its idempotency key. */;
      key: string /** The step's input. */;
      input: Json;
    })
  | (At & { /** An attempt gave an output. */ type: "StepCompleted" /** The attempt. */; attempt: number /** What it gave. */; output: Json })
  | (At & { /** An attempt failed. */ type: "StepFailed" /** The attempt. */; attempt: number /** Why. */; failure: Failure })
  | (At & {
      /** A durable timer was set. */
      type: "TimerScheduled";
      /** The timer's id. */
      timer: string;
      /** Why: a sleep, a retry's delay or a timeout. */
      cause: "sleep" | "retry" | "timeout";
      /** When it is due, in ms since 1970. */
      at: number;
    })
  | { /** A timer was due. */ type: "TimerFired" /** The timer's id. */; timer: string }
  | { /** A signal arrived. */ type: "SignalReceived" /** Its name. */; name: string /** What it carried. */; payload: Json }
  | (At & { /** A waiting node took a signal. */ type: "SignalTaken" /** Its name. */; name: string })
  | { /** The flow moved. */ type: "Transitioned" /** From this node. */; from: string /** To this one. */; to: string }
  | (At & { /** A parallel branch started. */ type: "BranchStarted" /** Its first node. */; branch: string })
  | (At & { /** A parallel branch ended. */ type: "BranchJoined" /** Its first node. */; branch: string })
  | (At & {
      /** A child run started. */
      type: "ChildStarted";
      /** The child's run id. */
      run: string;
      /** The child's workflow. */
      workflow: string;
      /** Its version. */
      version: number;
      /** Its input. */
      input: Json;
    })
  | (At & {
      /** A child run ended. */ type: "ChildFinished" /** The child's run id. */;
      run: string /** What it gave. */;
      output?: Json /** Why it failed. */;
      failure?: Failure;
    })
  | (At & {
      /** A compensation was scheduled. */ type: "CompensationScheduled" /** The undo node. */;
      undo: string /** The attempt. */;
      attempt: number /** Its idempotency key. */;
      key: string;
    })
  | (At & { /** A compensation ran. */ type: "CompensationCompleted" /** The undo node. */; undo: string /** The attempt. */; attempt: number })
  | (At & {
      /** A compensation failed. */ type: "CompensationFailed" /** The undo node. */;
      undo: string /** The attempt. */;
      attempt: number /** Why. */;
      failure: Failure;
    })
  | { /** Someone asked to cancel the run. */ type: "CancelRequested" /** Why. */; reason?: string | null }
  | { /** The run ended well. */ type: "WorkflowCompleted" /** Its output. */; output: Json }
  | { /** The run failed. */ type: "WorkflowFailed" /** Why. */; failure: Failure }
  | { /** The run was cancelled. */ type: "WorkflowCancelled" };

/** One numbered fact of a run's journal. */
export interface Entry {
  /** Its sequence number: 1, 2, 3... without gaps. */
  seq: number;
  /** When the engine's clock wrote it, in ms since 1970. */
  at: number;
  /** What happened. A journal stores it as given and never needs to understand it. */
  event: JournalEvent;
}

/** Where runs are kept: the whole state of a run is its journal. */
export interface Journal {
  /** Every entry of the run in order; an empty list for a run never started. */
  read(run: string): Entry[] | Promise<Entry[]>;
  /**
   * Appends the entries, all or none, only when the run's journal still ends at `expected` (0 for an empty one);
   * otherwise throws a `ConflictError`, so two workers never advance one run.
   */
  append(run: string, expected: number, entries: Entry[]): void | Promise<void>;
  /** The ids of the runs whose journal holds no `WorkflowCompleted`, `WorkflowFailed` or `WorkflowCancelled`. */
  open(): string[] | Promise<string[]>;
}
