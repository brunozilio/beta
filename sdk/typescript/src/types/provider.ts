import type { Block, Message } from "./conversation";
import type { Json, Metadata } from "./json";
import type { Effort, LanguageModel, Model } from "./models";
import type { Clock, Http, Random } from "./ports";

/** A sign-in's tokens. */
export interface Tokens {
  /** The token sent with each call. */
  access_token: string;
  /** The token that renews it. */
  refresh_token: string;
  /** The account it signs in to. */
  account_id: string;
  /** When the access token expires, if known. */
  expires_at: string | null;
  /** The account's email, if known. */
  email: string | null;
  /** The account's subject, if known. */
  subject: string | null;
  /** Anything else the provider keeps with them. */
  client: Json | null;
}

/** A provider instance's sign-in, read before a call and put back after a renewal. */
export interface Config {
  /** The API key of a key sign-in. */
  api_key: string;
  /** The API's address, empty for the provider's own. */
  base_url: string;
  /** How it signed in, such as `key`. */
  method: string;
  /** The tokens of a browser or code sign-in. */
  auth: Tokens | null;
}

/** A form the engine posts to renew a sign-in. */
export interface Form {
  /** Where to post it. */
  url: string;
  /** The body's content type. */
  content_type: string;
  /** The body. */
  body: string;
  /** Headers sent with it. */
  headers: [string, string][];
}

/** What came back from posting the renewal `Form`. */
export interface TokenAnswer {
  /** The HTTP status. */
  status: number;
  /** The body. */
  body: string;
  /** The tokens being renewed. */
  previous: Tokens | null;
  /** The time, in milliseconds since the epoch. */
  now_ms: number;
}

/** How a provider renews an expired sign-in: the engine posts the `Form` itself on the first unauthorized refusal and sends the turn again. */
export interface Renewal {
  /** The form to post, or null when it cannot renew. */
  refresh(ctx: ProviderContext, previous: Tokens): Form | null | Promise<Form | null>;
  /** Reads the new tokens from what the form answered. */
  tokens(ctx: ProviderContext, answer: TokenAnswer): Tokens | Promise<Tokens>;
  /** Whether a refusal with this status, besides unauthorized, renews the sign-in. */
  retriesAfterRefresh?(status: number): boolean;
}


/** Where a provider instance's sign-in lives; the core reads it and puts it back, knowing nothing of where. */
export interface Credentials {
  /** The sign-in, or null when there is none. */
  get(): Promise<Config | null>;
  /** Keeps a renewed sign-in. */
  put(config: Config): Promise<void>;
}


/** What a provider definition gets for its own work. */
export interface ProviderContext {
  /** The HTTP of the channel's ports. */
  http: Http;
  /** The time. */
  clock: Clock;
  /** Random values. */
  random: Random;
  /** The instance's settings. */
  settings: Record<string, string>;
  /** The machine's system and processor. */
  platform: { os: string; arch: string };
}


/** One model call, as a provider encodes it. */
export interface ModelTurn {
  /** The model's id at the provider. */
  model: string;
  /** The system prompt. */
  system: string;
  /** The conversation the model reads. */
  messages: Message[];
  /** The tools the model may call. */
  tools: { name: string; description: string; schema: Json }[];
  /** How hard the model works. */
  effort: string;
  /** The output tokens to ask for. */
  max_tokens: number;
  /** How long to cache the prefix, and under which key. */
  intent: { cache: "long" | "short" | "none" | null; key: string | null } | null;
  /** The conversation's id. */
  conversation: string;
}


/** The HTTP request a provider builds; the engine sends it. */
export interface Call {
  /** Where to send it. */
  url: string;
  /** Its headers. */
  headers: [string, string][];
  /** The body, or null for none. */
  body: string | null;
}


/** One frame of a streamed answer, as the provider's `framing` cuts it. */
export type Frame =
  /** A server-sent event. */
  | { kind: "sse"; event: string; data: string }
  /** A binary frame, its payload in base64. */
  | { kind: "binary"; headers: [string, string][]; payload: string }
  /** One line of newline-delimited JSON. */
  | { kind: "json"; value: Json };


/** The tokens a call used, as the provider reports them. */
export interface TokenUsage {
  /** Input tokens. */
  input: number | null;
  /** Output tokens. */
  output: number | null;
  /** Input tokens read from the cache. */
  cache_read: number | null;
  /** Input tokens written to the cache. */
  cache_write: number | null;
  /** Web searches made. */
  searches: number | null;
  /** Credits charged, when the provider counts in credits. */
  credits: number | null;
}


/** A refused call, and whether the core waits, signs in again or gives up. */
export interface Refusal {
  /** `unauthorized` renews the sign-in, `too_long` fires `ContextFull`, `overloaded` and `network` are tried again, `provider` gives up. */
  kind: "unauthorized" | "too_long" | "overloaded" | "provider" | "network";
  /** What to do next. */
  message: string;
  /** How long to wait before trying again, when the provider says. */
  retry_after_ms: number | null;
}


/** What a provider reads from its frames. */
export type StreamEvent =
  /** A piece of the answer. */
  | { type: "text"; text: string }
  /** A piece of the reasoning. */
  | { type: "thinking"; text: string }
  /** Closes the reasoning with its signature. */
  | { type: "seal"; payload: string | null; origin: string | null }
  /** Ends the block under way. */
  | { type: "break" }
  /** A whole block, such as a tool call. */
  | { type: "block"; block: Block }
  /** A piece of a tool call's arguments. */
  | { type: "tool_input"; name: string; piece: string }
  /** A web search began. */
  | { type: "searching"; id: string; query: string }
  /** A web search ended. */
  | { type: "searched"; id: string; found: string }
  /** The tokens the call used. */
  | { type: "usage"; usage: TokenUsage }
  /** Why the model stopped. */
  | { type: "stop"; reason: "end_turn" | "tool_use" | "max_tokens" | "refusal" | "pause_turn" }
  /** The model that served the call, when it is not the one asked. */
  | { type: "served"; model: string }
  /** The stream failed. */
  | { type: "error"; refusal: Refusal }
  /** The stream ended. */
  | { type: "done" };


/** How to speak to one API. Pure: the engine does the HTTP of every turn, the definition builds the request and reads the answer. */
export interface ProviderDefinition {
  /** Free fields the channel keeps on it. */
  metadata?: Metadata;
  /** Who it is and how it streams. */
  info: {
    /** Its id, the `<provider>` of `<provider>:<model>`. */
    id: string;
    name: string;
    /** What a person reads. */
    label: string;
    /** How a person signs in. */
    access: "key" | "browser" | "code";
    /** Where a channel lists it among others. */
    rank: number;
    /** The context window of a model it does not describe. */
    window: number;
    /** How its answers are cut into frames. */
    framing: "sse" | "binary" | "ndjson";
  };
  /** Its settings and their defaults, such as `max_output_tokens`. */
  settings: [string, string][];
  /** The model names it owns, whether it serves any model, and aliases. */
  routing?: { owns: string[]; serves_all: boolean; aliases: [string, string][] };
  /** The rates of its models, for the estimated cost of a call. */
  pricing?: Json;
  /** The API's address. */
  base(ctx: ProviderContext, config: Config): string;
  /** The headers of every request. */
  headers(ctx: ProviderContext, config: Config): [string, string][];
  /** Builds the request of a turn and the state its frames are read with; a throw is a `Refusal`. */
  encode(ctx: ProviderContext, config: Config, turn: ModelTurn): Promise<{ call: Call; state: unknown }>;
  /** Reads one frame into events, with the state `encode` gave. `end` is true for the last frame of a stream that has closed. */
  frame(state: unknown, frame: Frame, end: boolean): StreamEvent[];
  /** The events of a stream that closed with no frame left to carry `end`, such as the `done` of an API whose stream simply closes. */
  end?(state: unknown): StreamEvent[];
  /** Names a refused answer from its status, its body and its `headers`, such as `retry-after`. */
  classify(status: number, body: string, headers: [string, string][]): Refusal;
  /** The models the account lists. */
  catalog(ctx: ProviderContext, config: Config): Promise<Model[]>;
  /** How it renews an expired sign-in, if it does. */
  session?: Renewal;
}


/** A provider instance: its definition, settings and credentials. Called with a model's id, it gives the model an agent runs on. */
export interface Provider {
  /** The model `id` of this instance, with an effort. */
  (id: string, options?: { effort?: Effort }): LanguageModel;
  /** The definition's id. */
  readonly id: string;
  /** How it speaks to its API. */
  readonly definition: ProviderDefinition;
  /** Where its sign-in lives. */
  readonly credentials: Credentials;
  /** Its settings, over the definition's defaults. */
  readonly settings: Record<string, string>;
  /** Free fields the channel keeps on it. */
  metadata: Metadata;
  /** The models its account lists, through the definition's `catalog`. */
  models(): Promise<Model[]>;
}
