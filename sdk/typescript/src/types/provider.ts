import type { Block, Message } from "./conversation";
import type { Json, Metadata } from "./json";
import type { Effort, LanguageModel, Model } from "./models";
import type { Clock, Http, Random } from "./ports";

export interface Tokens {
  access_token: string;
  refresh_token: string;
  account_id: string;
  expires_at: string | null;
  email: string | null;
  subject: string | null;
  client: Json | null;
}

export interface Config {
  api_key: string;
  base_url: string;
  method: string;
  auth: Tokens | null;
}

export interface Form {
  url: string;
  content_type: string;
  body: string;
  headers: [string, string][];
}

export interface TokenAnswer {
  status: number;
  body: string;
  previous: Tokens | null;
  now_ms: number;
}

export interface Renewal {
  refresh(ctx: ProviderContext, previous: Tokens): Form | null | Promise<Form | null>;
  tokens(ctx: ProviderContext, answer: TokenAnswer): Tokens | Promise<Tokens>;
  retriesAfterRefresh?(status: number): boolean;
}


export interface Credentials {
  get(): Promise<Config | null>;
  put(config: Config): Promise<void>;
}


export interface ProviderContext {
  http: Http;
  clock: Clock;
  random: Random;
  settings: Record<string, string>;
  platform: { os: string; arch: string };
}


export interface ModelTurn {
  model: string;
  system: string;
  messages: Message[];
  tools: { name: string; description: string; schema: Json }[];
  effort: string;
  max_tokens: number;
  intent: { cache: "long" | "short" | "none" | null; key: string | null } | null;
  conversation: string;
}


export interface Call {
  url: string;
  headers: [string, string][];
  body: string | null;
}


export type Frame =
  | { kind: "sse"; event: string; data: string }
  | { kind: "binary"; headers: [string, string][]; payload: string }
  | { kind: "json"; value: Json };


export interface TokenUsage {
  input: number | null;
  output: number | null;
  cache_read: number | null;
  cache_write: number | null;
  searches: number | null;
  credits: number | null;
}


export interface Refusal {
  kind: "unauthorized" | "too_long" | "overloaded" | "provider" | "network";
  message: string;
  retry_after_ms: number | null;
}


export type StreamEvent =
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "seal"; payload: string | null; origin: string | null }
  | { type: "break" }
  | { type: "block"; block: Block }
  | { type: "tool_input"; name: string; piece: string }
  | { type: "searching"; id: string; query: string }
  | { type: "searched"; id: string; found: string }
  | { type: "usage"; usage: TokenUsage }
  | { type: "stop"; reason: "end_turn" | "tool_use" | "max_tokens" | "refusal" | "pause_turn" }
  | { type: "served"; model: string }
  | { type: "error"; refusal: Refusal }
  | { type: "done" };


export interface ProviderDefinition {
  metadata?: Metadata;
  info: {
    id: string;
    name: string;
    label: string;
    access: "key" | "browser" | "code";
    rank: number;
    window: number;
    framing: "sse" | "binary" | "ndjson";
  };
  settings: [string, string][];
  routing?: { owns: string[]; serves_all: boolean; aliases: [string, string][] };
  pricing?: Json;
  base(ctx: ProviderContext, config: Config): string;
  headers(ctx: ProviderContext, config: Config): [string, string][];
  encode(ctx: ProviderContext, config: Config, turn: ModelTurn): Promise<{ call: Call; state: unknown }>;
  frame(state: unknown, frame: Frame): StreamEvent[];
  classify(status: number, body: string): Refusal;
  catalog(ctx: ProviderContext, config: Config): Promise<Model[]>;
  session?: Renewal;
}


export interface Provider {
  (id: string, options?: { effort?: Effort }): LanguageModel;
  readonly id: string;
  readonly definition: ProviderDefinition;
  readonly credentials: Credentials;
  readonly settings: Record<string, string>;
  metadata: Metadata;
  models(): Promise<Model[]>;
}

