import type { Outcome } from "./conversation";
import type { Json } from "./json";

/** What a screen draws, as a turn runs. */
export type SessionEvent =
  /** A turn began. */
  | { type: "turn_start" }
  /** A piece of the answer. */
  | { type: "text"; text: string }
  /** A piece of the model's reasoning. */
  | { type: "thinking"; text: string }
  /** The model called a tool: the id it gave the call, the tool, its arguments and the tool's preview. */
  | { type: "tool_call"; id: string; name: string; args: Json; preview?: string | null }
  /** The call with that `id` finished. */
  | { type: "tool_result"; id: string; name: string; ok: boolean; text: string; preview?: string | null }
  /** What a running tool printed so far (`ToolContext.printed`). */
  | { type: "running"; text: string }
  /** The main agent's last model call: its input, output and the model's window. */
  | { type: "usage"; input: number; output: number; window: number }
  /** A line on screen: a retry, or a hook's `show`. */
  | { type: "note"; text: string }
  /** A skill was loaded. */
  | { type: "skill"; skill: string; args: string }
  /** A subagent started in the thread `id`, with the `Agent` call's arguments. */
  | { type: "agent_start"; id: string; agent: string; label: string; args: Json }
  /** A subagent, or an agent a hook runs, called a tool: `step` names the call, `tokens` the output tokens since its last step. */
  | { type: "agent_step"; id: string; label: string; tool: string; step: string; tokens: number }
  /** A piece of the answer of the subagent in the thread `id`. */
  | { type: "agent_text"; id: string; text: string }
  /** A tool call of the subagent in the thread `id` finished. */
  | { type: "agent_result"; id: string; ok: boolean; text: string }
  /** A subagent finished with its report. */
  | { type: "agent_done"; id: string; label: string; ok: boolean; text: string }
  /** A channel's own event (`ToolContext.emit`). */
  | { type: "custom"; name: string; data: Json }
  /** The turn ended. */
  | { type: "turn_end"; outcome: Outcome }
  /** Something failed outside a turn, such as adding a folder. */
  | { type: "error"; message: string };


/** A call the engine asks the person about, when a hook answered `confirm` or no hook answered. */
export interface Approval {
  /** The tool called. */
  tool: string;
  /** The call's arguments. */
  args: Json;
  /** The tool's preview of the call. */
  preview?: string;
  /** The `confirm` of the hook that asked. */
  reason?: string;
  /** The thread of the agent that made the call (`explore-1`, or the agent a hook ran); absent for the main agent. */
  from?: string;
}


/** The person's answer; a `no` refuses the call. */
export type ApprovalAnswer = "yes" | "no";


/** What the engine asks the channel. */
export interface Handlers {
  /** Asks the person about a call. Without it the session is unattended and such a call is refused. */
  approve?(request: Approval): Promise<ApprovalAnswer>;
}
