import type { Json } from "./protocol";
import type { Message } from "./conversation";
import type { Model, Effort, LanguageModel } from "./models";
import type { Http, Clock, Random } from "./ports";

/**
 * A provider instance: `const openai = createProvider(definition, { credentials })`,
 * then `openai("gpt-5", { effort: "high" })` is a model an agent runs on.
 */
export interface Provider {
  (id: string, options?: { effort?: Effort }): LanguageModel;
  readonly id: string;
  metadata: import("./extensions").Metadata;
  models(): Promise<Model[]>;
}

/** A provider's sign-in, read before a call and kept again after a renewal. */
export interface Credentials {
  get(): Promise<Config | null>;
  put(config: Config): Promise<void>;
}

/**
 * `sdk::Provider`: how to speak to one API, brought by the channel. Pure: it builds
 * the request and reads the frames; the engine does the HTTP and the stream.
 */
export interface ProviderDefinition {
  metadata?: import("./extensions").Metadata;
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
  /** The request for a turn and the state its stream keeps. */
  encode<S>(ctx: ProviderContext, config: Config, turn: ModelTurn): Promise<{ call: Call; state: S }>;
  frame<S>(state: S, frame: Frame): StreamEvent[];
  classify(status: number, body: string): Refusal;
  catalog(ctx: ProviderContext, config: Config): Promise<Model[]>;
  /** Renews an expired sign-in on the first refusal; the core keeps it through the instance's `credentials`. */
  session?: { refresh(ctx: ProviderContext, config: Config): Promise<Config> };
}

export interface ProviderContext {
  http: Http;
  clock: Clock;
  random: Random;
  settings: Record<string, string>;
  platform: { os: string; arch: string };
}

/** `sdk::Config`: a stored sign-in. */
export interface Config {
  api_key: string;
  base_url: string;
  method: string;
  auth: {
    access_token: string;
    refresh_token: string;
    account_id: string;
    expires_at: string | null;
    email: string | null;
    subject: string | null;
    client: Json | null;
  } | null;
}

/** `sdk::Turn`: what one model call sends. */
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

/** `sdk::Event`. */
export type StreamEvent =
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "seal"; payload: string | null; origin: string | null }
  | { type: "break" }
  | { type: "block"; block: import("./conversation").Block }
  | { type: "tool_input"; name: string; piece: string }
  | { type: "searching"; id: string; query: string }
  | { type: "searched"; id: string; found: string }
  | { type: "usage"; usage: TokenUsage }
  | { type: "stop"; reason: "end_turn" | "tool_use" | "max_tokens" | "refusal" | "pause_turn" }
  | { type: "served"; model: string }
  | { type: "error"; refusal: Refusal }
  | { type: "done" };

export interface TokenUsage {
  input: number | null;
  output: number | null;
  cache_read: number | null;
  cache_write: number | null;
  searches: number | null;
  credits: number | null;
}

/** `sdk::Refusal`: tells the engine whether to wait, sign in again or give up. */
export interface Refusal {
  kind: "unauthorized" | "too_long" | "overloaded" | "provider" | "network";
  message: string;
  retry_after_ms: number | null;
}
