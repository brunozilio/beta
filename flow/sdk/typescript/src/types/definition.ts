import type { Json } from "./json";

/** A duration: whole milliseconds, or text such as `"250ms"`, `"30s"`, `"5m"`, `"2h"`, `"7d"`, `"1w"` or `"1h30m"`. */
export type Duration = number | string;

/** How a parallel node joins its branches. */
export type Join = "all" | "any" | { /** How many branches must end before the flow goes on. */ count: number };

/** A comparison operator of a condition. */
export type Operator = "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "in" | "contains";

/** A declarative test over the run's state `{ input, steps, signals }`. */
export type Condition =
  | {
      /** A state path that starts with `input`, `steps` or `signals`, such as `steps.charge.status`. */
      path: string;
      /** How the value at `path` is compared. */
      op: Operator;
      /** The literal it is compared with; a list for `in`. */
      value: Json;
    }
  | {
      /** A state path that must be present, even when its value is null. */
      path: string;
      /** Always `exists`. */
      op: "exists";
    }
  | { /** Every condition holds. */ all: Condition[] }
  | { /** At least one condition holds. */ any: Condition[] }
  | { /** The condition does not hold. */ not: Condition };

/** How a failed step is tried again, as the engine reads it. */
export interface RetryJson {
  /** Attempts in all, the first included; 1 by default. */
  max_attempts?: number;
  /** The first delay in ms; 1000 by default. */
  initial?: number;
  /** What each delay is multiplied by, at least 1; 2 by default. */
  factor?: number;
  /** The longest delay in ms; 60000 by default. */
  max?: number;
  /** The share of each delay drawn at random, from 0 to 1; 0 by default. */
  jitter?: number;
}

/** A circuit breaker shared by every step that names its key. */
export interface BreakerJson {
  /** The breaker's name. */
  key: string;
  /** Failures in a row that open it. */
  failures: number;
  /** How long it stays open, in ms. */
  cooldown: number;
}

/** A step's policy, as the engine reads it. */
export interface PolicyJson {
  /** How it is tried again. */
  retry?: RetryJson;
  /** The time limit of one attempt in ms. */
  start_to_close?: number;
  /** The time limit of the step with all its attempts in ms. */
  schedule_to_close?: number;
  /** The breaker it counts toward. */
  breaker?: BreakerJson;
}

/** A case of a branch node. */
export interface Case {
  /** The condition that picks this case. */
  when: Condition;
  /** The node the flow goes to. */
  to: string;
}

/** What every node has. */
interface NodeBase {
  /** The node's id, unique in the workflow; a step's id names its function. */
  id: string;
  /** The node the flow goes to next; none ends the run, or the branch of a parallel. */
  next?: string;
}

/** A node that runs the channel's function named by its id. */
export interface StepNode extends NodeBase {
  /** Always `step`. */
  kind: "step";
  /** Retries, time limits and breaker. */
  policy?: PolicyJson;
  /** The step node that compensates this one when the run fails or is cancelled. */
  undo?: string;
  /** The node that takes over when this step fails for good. */
  on_error?: string;
}

/** A node that fans out to each branch's first node and joins them. */
export interface ParallelNode extends NodeBase {
  /** Always `parallel`. */
  kind: "parallel";
  /** The first node of each branch. */
  branches: string[];
  /** When the flow goes on; `all` by default. */
  join?: Join;
}

/** A node whose first case that holds names the next node. */
export interface BranchNode {
  /** The node's id. */
  id: string;
  /** Always `branch`. */
  kind: "branch";
  /** The cases, tried in order. */
  cases: Case[];
  /** The node the flow goes to when no case holds. */
  otherwise?: string;
}

/** A durable timer of a fixed length. */
export interface SleepNode extends NodeBase {
  /** Always `sleep`. */
  kind: "sleep";
  /** How long, in ms. */
  duration: number;
}

/** A durable timer until a moment. */
export interface UntilNode extends NodeBase {
  /** Always `until`. */
  kind: "until";
  /** A time in ms since 1970, or a state path whose value is one. */
  at: number | string;
}

/** A node that waits for an external signal. */
export interface SignalNode extends NodeBase {
  /** Always `signal`. */
  kind: "signal";
  /** The signal's name. */
  name: string;
  /** How long to wait in ms; past it the flow goes on without the signal. */
  timeout?: number;
}

/** A node that runs a child workflow with its own journal. */
export interface SubNode extends NodeBase {
  /** Always `sub`. */
  kind: "sub";
  /** The child workflow's name. */
  workflow: string;
  /** The child workflow's version. */
  version: number;
  /** The node that takes over when the child run fails; it gets the failure as its input. Without it the parent fails too. */
  on_error?: string;
}

/** Any node of a workflow. */
export type Node = StepNode | ParallelNode | BranchNode | SleepNode | UntilNode | SignalNode | SubNode;

/** A workflow as data, exactly as the engine reads it. */
export interface Definition {
  /** The workflow's name. */
  name: string;
  /** Its version, at least 1; a run is always decided with the version it started with. */
  version: number;
  /** The id of the first node. */
  start: string;
  /** Every node. */
  nodes: Node[];
  /** How many transitions a run may make before it fails; 1000 by default. */
  max_transitions?: number;
}
