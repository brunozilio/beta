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
  /** The background task the request comes from, when a background agent asks its parent session. */
  from?: string;
}

/**
 * "Always" is the channel's: its dialog remembers the tool and its `PreToolUse`
 * hook answers `allow` for it. For a background agent's request (`from`) the
 * channel keeps the choice where that agent's own hook reads it, so it holds
 * only there.
 */
export type ApprovalAnswer = "yes" | "no";
