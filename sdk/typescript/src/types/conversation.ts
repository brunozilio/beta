import type { Json } from "./json";

/** Who wrote a message. */
export type Role = "user" | "assistant";


/** An image, base64 encoded. */
export interface Image {
  /** Its MIME type, such as `image/png`. */
  media_type: string;
  /** Its bytes in base64. */
  data: string;
}


/** One piece of a message. */
export type Block =
  /** Text the person or the model wrote. */
  | { type: "text"; text: string }
  /** Text a hook added for the model to read with the message (a hook's `context`). */
  | { type: "reminder"; text: string }
  /** An image the person sent. */
  | { type: "image"; image: Image }
  /** A tool call the model made: the id it gave the call, the tool and its arguments. */
  | { type: "tool_use"; id: string; name: string; input: Json }
  /** The result of the call with that `id`, as the model reads it. */
  | { type: "tool_result"; id: string; content: string; is_error: boolean; images: Image[] | null }
  /** The model's reasoning, with the provider's signature (`payload`) when it signs it. */
  | { type: "thinking"; text: string; payload: string | null; origin: string | null }
  /** A block only the provider named by `origin` understands, kept as it came. */
  | { type: "native"; origin: string; item: Json };


/** A message of the conversation. */
export interface Message {
  /** Who wrote it. */
  role: Role;
  /** Its pieces, in order. */
  blocks: Block[];
}


/** What the person sends. */
export interface Prompt {
  /** The words. */
  text: string;
  /** Images sent with it. */
  images?: Image[];
  /** Text the model reads after the words, as a `reminder` block. */
  extra?: string;
}


/** How a turn ended. */
export interface Outcome {
  /** The last answer, or the refusal when it ended in `error`. */
  text: string;
  /** The input tokens of the turn's last model call. */
  input: number;
  /** The output tokens of the turn's last model call. */
  output: number;
  /** `done`, `cancelled` (stopped with `cancel`) or `error` (`text` is then the refusal); the engine sends no `stopped`. */
  ended: "done" | "cancelled" | "stopped" | "error";
}
