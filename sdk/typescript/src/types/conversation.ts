import type { Json } from "./json";

export type Role = "user" | "assistant";


export interface Image {
  media_type: string;
  data: string;
}


export type Block =
  | { type: "text"; text: string }
  | { type: "reminder"; text: string }
  | { type: "image"; image: Image }
  | { type: "tool_use"; id: string; name: string; input: Json }
  | { type: "tool_result"; id: string; content: string; is_error: boolean; images: Image[] | null }
  | { type: "thinking"; text: string; payload: string | null; origin: string | null }
  | { type: "native"; origin: string; item: Json };


export interface Message {
  role: Role;
  blocks: Block[];
}


export interface Prompt {
  text: string;
  images?: Image[];
  extra?: string;
}


export interface Outcome {
  text: string;
  input: number;
  output: number;
  ended: "done" | "cancelled" | "stopped" | "error";
}

