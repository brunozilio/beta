import type { Json } from "./protocol";
import type { Outcome } from "./conversation";
import type { Spent } from "./usage";

/** `sdk::Show`, plus the turn's start and end: everything a screen draws, as data. */
export type SessionEvent =
  | { type: "turn_start" }
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "tool_call"; id: string; name: string; args: Json; preview?: string }
  | { type: "tool_result"; id: string; name: string; ok: boolean; text: string; preview?: string }
  | { type: "running"; text: string }
  /** The main agent's last model call. */
  | { type: "usage"; input: number; output: number; window: number }
  /** Retries and what hooks say on screen. */
  | { type: "note"; text: string }
  | { type: "skill"; skill: string; args: string }
  | { type: "agent_start"; id: string; agent: string; label: string; args: Json }
  | { type: "agent_step"; id: string; label: string; tool: string; step: string; tokens: number }
  | { type: "agent_text"; id: string; text: string }
  | { type: "agent_result"; id: string; ok: boolean; text: string }
  | { type: "agent_done"; id: string; label: string; ok: boolean; text: string }
  /** What the message's calls added up to. */
  | { type: "tally"; spent: Spent; took_ms: number }
  /** An event a channel's tool emitted (a todo list, a background job). */
  | { type: "custom"; name: string; data: Json }
  | { type: "turn_end"; outcome: Outcome }
  | { type: "error"; message: string };
