import type { Condition, Definition, Duration, Join } from "./definition";
import type { StepFunction, StepFunctions } from "./step";

/** How a failed step is tried again. */
export interface RetryOptions {
  /** Attempts in all, the first included; 1 by default. */
  maxAttempts?: number;
  /** The first delay; 1s by default. */
  initial?: Duration;
  /** What each delay is multiplied by, at least 1; 2 by default. */
  factor?: number;
  /** The longest delay; 60s by default. */
  max?: Duration;
  /** The share of each delay drawn at random, from 0 to 1; 0 by default. */
  jitter?: number;
}

/** A circuit breaker shared by every step that names its key. */
export interface BreakerOptions {
  /** The breaker's name. */
  key: string;
  /** Failures in a row that open it. */
  failures: number;
  /** How long it stays open. */
  cooldown: Duration;
}

/** Retries, time limits and breaker of a step or an undo. */
export interface PolicyOptions {
  /** How a failed attempt is tried again. */
  retry?: RetryOptions;
  /** The time limit of one attempt; past it the attempt's `AbortSignal` is aborted. */
  startToCloseTimeout?: Duration;
  /** The time limit of the step with all its attempts. */
  scheduleToCloseTimeout?: Duration;
  /** The breaker it counts toward. */
  breaker?: BreakerOptions;
}

/** A compensation written in full: its own node id, function and policy. */
export interface UndoOptions extends PolicyOptions {
  /** The undo's node id; `undo-<step id>` by default. */
  id?: string;
  /** The function that compensates the step. */
  fn: StepFunction;
}

/** A step's options. */
export interface StepOptions extends PolicyOptions {
  /** What compensates this step when the run fails or is cancelled after it completed. */
  undo?: StepFunction | UndoOptions;
  /** The node that takes over when this step fails for good. */
  onError?: string;
}

/** A parallel node's options. */
export interface ParallelOptions {
  /** When the flow goes on: every branch (`all`, the default), the first (`any`) or `{ count }`. */
  join?: Join;
}

/** A case of a branch. */
export interface BranchCase {
  /** The condition that picks it. */
  when: Condition;
  /** The node the flow goes to. */
  to: string;
}

/** A branch's options. */
export interface BranchOptions {
  /** The node when no case holds; the next node added after the branch by default. */
  otherwise?: string;
}

/** A signal wait's options. */
export interface SignalOptions {
  /** How long to wait; past it the flow goes on without the signal, and `signals.<name>` is left absent. */
  timeout?: Duration;
}

/** A sub node's options. */
export interface SubOptions {
  /** The node that takes over when the child run fails, given the failure as its input; without it the parent fails too. */
  onError?: string;
}

/** A child workflow named by name and version. */
export interface SubTarget {
  /** The child workflow, or its name. */
  workflow: Workflow | string;
  /** Its version; the given workflow's, or 1. */
  version?: number;
}

/** A workflow's options. */
export interface WorkflowOptions {
  /** Its version, at least 1; 1 by default. Raise it for every change once runs exist. */
  version?: number;
  /** How many transitions a run may make; 1000 by default. */
  maxTransitions?: number;
}

/** A workflow a worker registers: its definition and its step functions. */
export interface Workflow {
  /** Its name. */
  readonly name: string;
  /** Its version. */
  readonly version: number;
  /** The definition exactly as the engine reads it; throws when it is not whole. */
  definition(): Definition;
  /** The functions of its step and undo nodes, by node id. */
  steps(): StepFunctions;
  /** The workflows its `sub` nodes run, given as workflows; the worker registers them too. */
  children(): Workflow[];
}

/** The nodes a flow is built of; sequential calls chain `next`. */
export interface Flow<Self> {
  /** Adds a step running `fn`, named by `id`. */
  step(id: string, fn: StepFunction, options?: StepOptions): Self;
  /** Adds a parallel node; each branch is built in its own flow and ends at its last node. */
  parallel(id: string, branches: Record<string, (branch: BranchFlow) => BranchFlow>, options?: ParallelOptions): Self;
  /** Adds a branch node: the first case that holds names the next node. */
  branch(id: string, cases: BranchCase[], options?: BranchOptions): Self;
  /** Adds a durable timer of a fixed length. */
  sleep(id: string, duration: Duration): Self;
  /** Adds a durable timer until a date, a time in ms, or a state path such as `input.deadline`. */
  until(id: string, at: Date | number | string): Self;
  /** Adds a wait for the signal `name`. */
  waitForSignal(id: string, name: string, options?: SignalOptions): Self;
  /** Adds a child run of another workflow. */
  sub(id: string, target: Workflow | SubTarget, options?: SubOptions): Self;
  /** Sends the last node on to `node`, earlier (a cycle, which must pass a branch) or later; the next node added starts unlinked. */
  goto(node: string): Self;
}

/** A branch of a parallel node, built like a workflow. */
export interface BranchFlow extends Flow<BranchFlow> {}

/** The fluent builder `workflow()` gives. */
export interface WorkflowBuilder extends Flow<WorkflowBuilder>, Workflow {}
