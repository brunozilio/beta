import { context, signedIn } from "./define";
import { EngineError } from "./errors";
import * as wire from "./wire";
import type { Config, Json, ModelTurn, Ports, Provider, ProviderContext, Refusal, StreamEvent, TokenAnswer, Tokens } from "./types";

type Fields = { [key: string]: Json };

function fields(value: Json): Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}

export class Providers {
  private known = new Map<string, Provider>();
  private states = new Map<number, unknown>();
  private next = 0;

  constructor(private ports: Ports) {}

  add(provider: Provider): void {
    this.known.set(provider.id, provider);
  }

  get(id: string): Provider {
    const found = this.known.get(id);
    if (found === undefined) throw new EngineError(`no provider ${id} was given to a session; add it to an agent's model`);
    return found;
  }

  release(params: Json): void {
    this.states.delete(Number(fields(params).state));
  }

  async call(method: string, params: Json): Promise<Json> {
    const given = fields(params);
    const provider = this.get(String(given.provider));
    const call = fields(given.call ?? null);
    const ctx = context(wire.settings(fields(given.ctx ?? null).settings ?? null), this.ports);
    const definition = provider.definition;
    const config = (call.config ?? null) as unknown as Config;
    switch (method) {
      case "base":
        return definition.base(ctx, config);
      case "headers":
        return definition.headers(ctx, config);
      case "encode":
        return this.encode(provider, ctx, call);
      case "frame":
        return this.frame(provider, call);
      case "classify":
        return wire.refusal(definition.classify(Number(call.status), String(call.body ?? ""), pairs(call.headers ?? null)));
      case "catalog":
      case "check":
        return null;
      case "session.refresh":
      case "session.tokens":
      case "session.retries_after_refresh":
        return this.renew(provider, ctx, method, call);
      case "finish":
        return (await definition.catalog(ctx, config ?? (await signedIn(provider)))).map((each) => wire.model(each, provider.id));
      default:
        throw new EngineError(`this channel's providers answer no ${method}`);
    }
  }

  private async encode(provider: Provider, ctx: ProviderContext, call: Fields): Promise<Json> {
    const config = call.config as unknown as Config;
    let encoded: Awaited<ReturnType<Provider["definition"]["encode"]>>;
    try {
      encoded = await provider.definition.encode(ctx, config, call.turn as unknown as ModelTurn);
    } catch (error) {
      const refusal = refused(error);
      throw new EngineError(refusal.message, wire.refusal(refusal));
    }
    this.next += 1;
    this.states.set(this.next, encoded.state);
    const body = encoded.call.body;
    return {
      url: encoded.call.url,
      headers: encoded.call.headers,
      body: body === null ? null : (JSON.parse(body) as Json),
      state: this.next,
      framing: provider.definition.info.framing,
    };
  }

  private async renew(provider: Provider, ctx: ProviderContext, method: string, call: Fields): Promise<Json> {
    const renewal = provider.definition.session;
    if (renewal === undefined) throw new EngineError(`the provider ${provider.id} renews no sign-in; give its definition a session`);
    if (method === "session.retries_after_refresh") return renewal.retriesAfterRefresh?.(Number(call.status)) ?? false;
    if (method === "session.refresh") {
      const form = await renewal.refresh(ctx, call.previous as unknown as Tokens);
      return form === null ? null : (form as unknown as Json);
    }
    const answer: TokenAnswer = {
      status: Number(call.status),
      body: String(call.body ?? ""),
      previous: (call.previous ?? null) as unknown as Tokens | null,
      now_ms: Number(call.now_ms ?? 0),
    };
    return (await renewal.tokens(ctx, answer)) as unknown as Json;
  }

  private frame(provider: Provider, call: Fields): Json {
    const id = Number(call.state);
    if (!this.states.has(id)) throw new EngineError("the channel no longer holds that stream; send the turn again");
    const state = this.states.get(id);
    const frames = Array.isArray(call.frames) ? call.frames : [];
    const end = call.end === true;
    const definition = provider.definition;
    const last = frames.length - 1;
    const events: StreamEvent[] = frames.flatMap((each, at) => definition.frame(state, wire.frame(each), end && at === last));
    if (end && frames.length === 0) events.push(...(definition.end?.(state) ?? []));
    return events.map(wire.event);
  }
}

function pairs(value: Json): [string, string][] {
  const given = Array.isArray(value) ? value : [];
  return given.flatMap((pair): [string, string][] => (Array.isArray(pair) ? [[String(pair[0]), String(pair[1])]] : []));
}

function refused(error: unknown): Refusal {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as Refusal;
  }
  return { kind: "provider", message: error instanceof Error ? error.message : String(error), retry_after_ms: null };
}

export async function credentials(provider: Provider, method: string, params: Json): Promise<Json> {
  if (method === "credentials.put") {
    await provider.credentials.put(fields(params).config as unknown as Config);
    return null;
  }
  return wire.config(await provider.credentials.get());
}
