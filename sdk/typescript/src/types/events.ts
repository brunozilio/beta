import type { Outcome } from "./conversation";
import type { Json } from "./json";

export type SessionEvent =
  | { type: "turn_start" }
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "tool_call"; id: string; name: string; args: Json; preview?: string | null }
  | { type: "tool_result"; id: string; name: string; ok: boolean; text: string; preview?: string | null }
  | { type: "running"; text: string }
  | { type: "usage"; input: number; output: number; window: number }
  | { type: "note"; text: string }
  | { type: "skill"; skill: string; args: string }
  | { type: "agent_start"; id: string; agent: string; label: string; args: Json }
  | { type: "agent_step"; id: string; label: string; tool: string; step: string; tokens: number }
  | { type: "agent_text"; id: string; text: string }
  | { type: "agent_result"; id: string; ok: boolean; text: string }
  | { type: "agent_done"; id: string; label: string; ok: boolean; text: string }
  | { type: "custom"; name: string; data: Json }
  | { type: "turn_end"; outcome: Outcome }
  | { type: "error"; message: string };


export interface Approval {
  tool: string;
  args: Json;
  preview?: string;
  reason?: string;
  from?: string;
}


export type ApprovalAnswer = "yes" | "no";


export interface Handlers {
  approve?(request: Approval): Promise<ApprovalAnswer>;
}

