import { BetaError } from "./errors";
import type { Peer } from "./peer";
import { beneath } from "./span";
import type {
  Agent, AnyHook, By, Context, HookContext, HookEvent, HookEvents, HookResult, Json, Message, Metadata, Signal,
  SessionEvent, Tool, ToolContext,
} from "./types";
import * as wire from "./wire";

type Fields = { [key: string]: Json };

export interface Seated {
  readonly id: string;
  readonly startedAt: number;
  metadata: Metadata;
  readonly main: Agent;
  readonly signal: Signal;
  agent(thread: string): Agent;
  messages(): Message[];
  skills(): string[];
  publish(event: SessionEvent): void;
  record(span: Json): void;
}

function fields(value: Json | undefined): Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}

function by(value: Json | undefined, thread: string): By {
  const given = fields(value);
  if (given.kind === "hook") return { kind: "hook", hook: String(given.hook ?? ""), event: String(given.event ?? "") };
  return { kind: "agent", thread: String(given.thread ?? thread) };
}

export function context(seated: Seated, peer: Peer, given: Json, within: number): Context {
  const ctx = fields(given);
  const turn = fields(ctx.turn);
  const thread = String(fields(ctx.agent).thread ?? "main");
  const ask = (method: string, params: Json) => peer.request(method, params, within);
  return {
    session: {
      id: seated.id,
      startedAt: seated.startedAt,
      agent: { thread: "main", definition: seated.main },
      get metadata() {
        return seated.metadata;
      },
      set metadata(value: Metadata) {
        seated.metadata = value;
      },
    },
    turn: { number: Number(turn.number ?? 0), startedAt: Number(turn.startedAt ?? 0), calls: Number(turn.calls ?? 0) },
    agent: { thread, definition: seated.agent(thread) },
    by: by(ctx.by, thread),
    root: String(ctx.root ?? ""),
    span: beneath((span) => seated.record(span), String(fields(ctx.span).trace ?? ""), String(fields(ctx.span).id ?? "")),
    signal: seated.signal,
    messages: () => seated.messages(),
    skills: () => seated.skills(),
    llm: async (request) => {
      const model = request.model === undefined ? null : `${request.model.provider.id}:${request.model.id}`;
      const params: Json = {
        label: request.label,
        messages: request.messages.map(wire.message),
        system: request.system ?? null,
        model,
        effort: request.model?.effort ?? null,
        prefix: request.prefix ?? "none",
        shown: request.shown ?? false,
      };
      return String(await ask("core.llm", params));
    },
    searches: async () => (await ask("core.searches", null)) === true,
    search: async (query) => (await ask("core.search", { query })) as unknown as { title: string; url: string; snippet: string }[],
    tool: async (name, args) => (await ask("core.tool", { name, args })) as unknown as { ok: boolean; text: string },
    runAgent: async (name, prompt) => String(await ask("core.agent", { name, prompt })),
    threads: async () => (await ask("core.threads", null)) as unknown as { id: string; agent: string; label: string }[],
    continue: async (thread, message) => String(await ask("core.continue", { thread, message })),
    setTask: async (task) => void (await ask("core.set_task", { task })),
    fire: async <E extends HookEvent>(event: E, input: HookEvents[E]["input"]) =>
      (await ask("core.fire", { event, input: input as unknown as Json })) as unknown as HookResult<E>,
  };
}

export function hookContext(seated: Seated, peer: Peer, given: Json, within: number, hook: AnyHook): HookContext {
  return { ...context(seated, peer, given, within), self: hook };
}

export function toolContext(seated: Seated, peer: Peer, given: Json, within: number, tool: Tool<any>): ToolContext {
  return {
    ...context(seated, peer, given, within),
    self: tool,
    printed: (text) => seated.publish({ type: "running", text }),
    emit: (event) => seated.publish(event),
  };
}

export function answered(result: HookResult | void, metadata: Metadata): Json {
  const given = (result ?? {}) as HookResult;
  const answer: Fields = { ...(given as unknown as Fields), metadata };
  if (given.messages !== undefined) {
    answer.messages = { from: given.messages.from, to: given.messages.to ?? null, with: given.messages.with.map(wire.message) };
  }
  return answer;
}

export function timed<T>(work: Promise<T>, milliseconds: number, name: string): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(
      () => reject(new BetaError(`the hook ${name} ran past its timeout of ${milliseconds} ms; make it faster or raise its timeout`)),
      milliseconds,
    );
  });
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}
