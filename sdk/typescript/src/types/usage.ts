/** One model call, as `PostModelCall` hands it to the channel to keep. */
export interface ModelCall {
  /** What made it: `main`, `aside`, a thread such as `explore-1`, `hook <agent>`, or a side call's label. */
  part: string;
  /** The model asked. */
  model: string;
  /** When it started, in milliseconds since the epoch. */
  at: number;
  /** How long it took, in milliseconds. */
  took?: number;
  /** The task the channel named with `setTask`. */
  task?: string;
  /** Input tokens. */
  input?: number;
  /** Output tokens. */
  output?: number;
  /** Input tokens read from the cache. */
  cache_read?: number;
  /** Input tokens written to the cache. */
  cache_write?: number;
  /** The credits the provider reported. */
  credits?: number;
  /** The estimated cost in dollars, when the call reports no credits and the provider's pricing lists the model. */
  cost?: number;
}


/** Calls added up. */
export interface Spent {
  /** The part or the model they are added up by. */
  part: string;
  /** How many calls. */
  calls: number;
  /** Input tokens. */
  input: number;
  /** Output tokens. */
  output: number;
  /** Input tokens read from the cache. */
  cache_read: number;
  /** Input tokens written to the cache. */
  cache_write: number;
  /** The time they took, in milliseconds. */
  took_ms: number;
  /** The credits charged, when any call reported some. */
  credits: number | null;
  /** The estimated cost in dollars, when any call had one. */
  cost: number | null;
}


/** What a session spent: in all, by part and by model. */
export interface Spend {
  /** Every call. */
  total: Spent;
  /** By what made them. */
  byPart: Spent[];
  /** By model. */
  byModel: Spent[];
}


/** The main agent's context after its last model call. */
export interface ContextUsage {
  /** Tokens in use. */
  used: number;
  /** The model's window. */
  window: number;
}
