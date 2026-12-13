import type { Json } from "./protocol";

/**
 * What the core asks the person, and only this: whether a tool call may run,
 * when a hook answered `confirm` or no hook answered at all. Questions, plans
 * and documents for approval are the channel's tools, which reach its screen
 * themselves.
 */
export interface Handlers {
  /** Without it the session is unattended: such a call is refused. */
  approve?(request: Approval): Promise<ApprovalAnswer>;
}

export interface Approval {
  /** The thread of the agent that made the call. */
  agent: string;
  tool: string;
  args: Json;
  /** The reason a `confirm` gave; absent when no hook answered. */
  reason?: string;
}

/** "Always" is the channel's: a hook that remembers the answer in `metadata`. */
export type ApprovalAnswer = "yes" | "no";
