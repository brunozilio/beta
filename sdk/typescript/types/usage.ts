/** One model call, as the core meters it (`harness::spend`). */
export interface ModelCall {
  part: string;
  model: string;
  task: string | null;
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
  took_ms: number;
  credits: number | null;
  cost: number | null;
  at_ms: number;
}

/** Calls added up: for a part, a task, a message or the session. */
export interface Spent {
  /** `main`, an agent thread (`explore-1`), or the label a hook gave its call (`title`, `compact`...). */
  part: string;
  calls: number;
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
  /** The largest context one call sent. */
  peak: number;
  took_ms: number;
  credits: number | null;
  cost: number | null;
}

export interface Spend {
  total: Spent;
  byPart: Spent[];
  byTask: (Spent & { task: string })[];
  byModel: (Spent & { model: string })[];
}

/** What fills the window now. */
export interface ContextUsage {
  system: number;
  tools: number;
  agents: number;
  skills: number;
  messages: number;
  window: number;
  used: number;
}
