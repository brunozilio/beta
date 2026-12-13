import type { Json } from "./protocol";

/** `sdk::Message`, `sdk::Block`: the conversation as it is saved in `sessions/<id>.jsonl`. */
export type Role = "user" | "assistant";

export interface Message {
  role: Role;
  blocks: Block[];
}

export interface Image {
  media_type: "image/png" | "image/jpeg" | "image/gif" | "image/webp" | string;
  /** Base64. */
  data: string;
}

export type Block =
  | { type: "text"; text: string }
  | { type: "reminder"; text: string }
  | { type: "image"; image: Image }
  | { type: "tool_use"; id: string; name: string; input: Json }
  | { type: "tool_result"; id: string; content: string; is_error: boolean; images: Image[] }
  | { type: "thinking"; text: string; payload: string | null; origin: string | null }
  | { type: "native"; origin: string; item: Json };

/** What the person sends: text, pasted images and an optional note added after it. */
export interface Prompt {
  text: string;
  images?: Image[];
  extra?: string;
}

/** `runtime::Outcome`: how a message ended. */
export interface Outcome {
  text: string;
  input: number;
  output: number;
  /** `stopped`: a `PreModelCall` hook ended it. */
  ended: "done" | "cancelled" | "stopped" | "error";
}
