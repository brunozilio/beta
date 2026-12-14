import { BetaError } from "./errors";
import type {
  Block, Capabilities, Config, Frame, Json, Message, Model, ProviderDefinition, Refusal, StreamEvent, TokenUsage,
} from "./types";

type Fields = { [key: string]: Json };

function object(value: Json, what: string): Fields {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new BetaError(`${what} is not an object`);
  }
  return value;
}

export function frame(value: Json): Frame {
  const given = object(value, "a frame");
  switch (given.type) {
    case "sse":
      return { kind: "sse", event: String(given.event ?? ""), data: String(given.data ?? "") };
    case "binary":
      return { kind: "binary", headers: (given.headers ?? []) as [string, string][], payload: String(given.payload ?? "") };
    default:
      return { kind: "json", value: given.value ?? null };
  }
}

function usage(given: TokenUsage): Json {
  return {
    input: given.input ?? null,
    output: given.output ?? null,
    cache_read: given.cache_read ?? null,
    cache_write: given.cache_write ?? null,
    searches: given.searches ?? null,
    cache_writes: null,
    modalities: [],
    credits: given.credits ?? null,
  };
}

export function refusal(given: Refusal): Json {
  return { kind: given.kind, message: given.message, retry_after_ms: given.retry_after_ms ?? null };
}

export function block(given: Block): Json {
  switch (given.type) {
    case "tool_result":
      return { ...given, images: (given.images ?? null) as unknown as Json };
    case "thinking":
      return { ...given, payload: given.payload ?? null, origin: given.origin ?? null };
    default:
      return given as unknown as Json;
  }
}

export function message(given: Message): Json {
  return { role: given.role, blocks: given.blocks.map(block) };
}

export function event(given: StreamEvent): Json {
  switch (given.type) {
    case "usage":
      return { type: "usage", usage: usage(given.usage) };
    case "error":
      return { type: "error", refusal: refusal(given.refusal) };
    case "block":
      return { type: "block", block: block(given.block) };
    case "seal":
      return { type: "seal", payload: given.payload ?? null, origin: given.origin ?? null };
    default:
      return given as unknown as Json;
  }
}

function capabilities(given: Capabilities | null): Json {
  if (given === null || given === undefined) return null;
  return {
    reasoning: given.reasoning ?? false,
    adaptive_thinking: given.adaptive_thinking ?? false,
    max_output_tokens: given.max_output_tokens ?? null,
    auto_compact_token_limit: given.auto_compact_token_limit ?? null,
    effective_context_window_percent: null,
    reasoning_levels: given.reasoning_levels ?? [],
    endpoints: given.endpoints ?? [],
    bytes: null,
    complete: given.complete ?? true,
  };
}

export function model(given: Model, provider: string): Json {
  const id = given.id.includes(":") ? given.id : `${provider}:${given.id}`;
  return {
    id,
    label: given.label ?? given.id,
    provider: given.provider ?? provider,
    window: given.window ?? null,
    capabilities: capabilities(given.capabilities),
  };
}

export function config(given: Config | null): Json {
  if (given === null) return null;
  const auth = given.auth;
  return {
    api_key: given.api_key ?? "",
    base_url: given.base_url ?? "",
    method: given.method ?? "",
    auth: auth === null || auth === undefined ? null : {
      access_token: auth.access_token ?? "",
      refresh_token: auth.refresh_token ?? "",
      account_id: auth.account_id ?? "",
      expires_at: auth.expires_at ?? null,
      email: auth.email ?? null,
      subject: auth.subject ?? null,
      client: auth.client ?? null,
    },
  };
}

export function declared(definition: ProviderDefinition): Json {
  const routing = definition.routing ?? { owns: [], serves_all: false, aliases: [] };
  const pricing = definition.pricing ?? { prices: [], prefixes: [], date: "", later_discount: null, search_price: null };
  return {
    info: { ...definition.info },
    settings: definition.settings.map(([key, value]) => [key, value]),
    routing: { owns: routing.owns, serves_all: routing.serves_all, aliases: routing.aliases, tier_models: [] },
    pricing,
    session: definition.session !== undefined,
    plan_limits: false,
    web_search: false,
    account: false,
  };
}

export function settings(value: Json): Record<string, string> {
  const pairs = Array.isArray(value) ? value : [];
  return Object.fromEntries(pairs.map((pair) => (Array.isArray(pair) ? [String(pair[0]), String(pair[1])] : ["", ""])));
}
