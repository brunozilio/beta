export interface ModelCall {
  part: string;
  model: string;
  at: number;
  took?: number;
  task?: string;
  input?: number;
  output?: number;
  cache_read?: number;
  cache_write?: number;
  credits?: number;
  cost?: number;
}


export interface Spent {
  part: string;
  calls: number;
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
  took_ms: number;
  credits: number | null;
  cost: number | null;
}


export interface Spend {
  total: Spent;
  byPart: Spent[];
  byModel: Spent[];
}


export interface ContextUsage {
  used: number;
  window: number;
}

