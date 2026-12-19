import { EngineError } from "./errors";
import { ports } from "./ports";
import type {
  Agent,
  Credentials,
  Effort,
  Hook,
  HookEvent,
  Json,
  LanguageModel,
  Metadata,
  Model,
  Provider,
  ProviderContext,
  ProviderDefinition,
  Skill,
  Tool,
} from "./types";

type Defined<T extends { metadata: Metadata }> = Omit<T, "metadata"> & { metadata?: Metadata };

const NAME = /^[A-Za-z][A-Za-z0-9_-]{0,63}$/;

function named(kind: string, name: unknown): void {
  if (typeof name !== "string" || !NAME.test(name)) {
    throw new EngineError(`the ${kind} name \`${String(name)}\` is not usable; start with a letter and use letters, digits, - and _`);
  }
}

function needs(kind: string, name: string, what: string, value: unknown): void {
  if (typeof value !== "string" || value.length === 0) {
    throw new EngineError(`the ${kind} ${name} has no ${what}; give it one`);
  }
}

export function defineTool<A extends Json>(tool: Defined<Tool<A>>): Tool<A> {
  named("tool", tool.name);
  needs("tool", tool.name, "description", tool.description);
  if (typeof tool.schema !== "object" || tool.schema === null || Array.isArray(tool.schema)) {
    throw new EngineError(`the tool ${tool.name} has no schema; give the JSON Schema of its arguments as an object`);
  }
  if (typeof tool.run !== "function") throw new EngineError(`the tool ${tool.name} has no run; give it one`);
  return { ...tool, metadata: tool.metadata ?? {} };
}

export function defineSkill(skill: Defined<Skill>): Skill {
  named("skill", skill.name);
  needs("skill", skill.name, "description", skill.description);
  needs("skill", skill.name, "instructions", skill.instructions);
  return { ...skill, metadata: skill.metadata ?? {} };
}

export function defineAgent(agent: Defined<Agent>): Agent {
  named("agent", agent.name);
  needs("agent", agent.name, "description", agent.description);
  if (typeof agent.instructions !== "string") throw new EngineError(`the agent ${agent.name} has no instructions; give it some`);
  if (agent.model === undefined) throw new EngineError(`the agent ${agent.name} has no model; give it one made by a provider`);
  return { ...agent, metadata: agent.metadata ?? {} };
}

export function defineHook<E extends HookEvent>(hook: Defined<Hook<E>>): Hook<E> {
  named("hook", hook.name);
  if (typeof hook.event !== "string" || hook.event.length === 0) throw new EngineError(`the hook ${hook.name} names no event`);
  if (typeof hook.run !== "function") throw new EngineError(`the hook ${hook.name} has no run; give it one`);
  return { ...hook, metadata: hook.metadata ?? {} } as Hook<E>;
}

export function defineProvider(definition: ProviderDefinition): ProviderDefinition {
  named("provider", definition.info?.id);
  return definition;
}

export function context(settings: Record<string, string>, chosen = ports): ProviderContext {
  return {
    http: chosen.http,
    clock: chosen.clock,
    random: chosen.random,
    settings,
    platform: { os: process.platform, arch: process.arch },
  };
}

export async function signedIn(provider: Provider): Promise<NonNullable<Awaited<ReturnType<Credentials["get"]>>>> {
  const config = await provider.credentials.get();
  if (config === null) throw new EngineError(`${provider.id} has no sign-in; give its credentials a key or a token`);
  return config;
}

export function createProvider(definition: ProviderDefinition, options: { credentials: Credentials; settings?: Record<string, string> }): Provider {
  defineProvider(definition);
  const settings: Record<string, string> = { ...Object.fromEntries(definition.settings), ...(options.settings ?? {}) };
  const model = (id: string, given?: { effort?: Effort }): LanguageModel => {
    const effort: Effort = given?.effort ?? "medium";
    const made: LanguageModel = {
      id,
      provider,
      effort,
      metadata: {},
      async describe(): Promise<Model> {
        const all = await provider.models();
        const found = all.find((each) => each.id === `${provider.id}:${id}` || each.id === id);
        if (found === undefined) throw new EngineError(`${provider.id} lists no model ${id}; pick one of provider.models()`);
        return found;
      },
      with: (changed) => model(id, { effort: changed.effort ?? effort }),
    };
    return made;
  };
  const provider = Object.assign(model, {
    id: definition.info.id,
    definition,
    credentials: options.credentials,
    settings,
    metadata: definition.metadata ?? {},
    async models(): Promise<Model[]> {
      return definition.catalog(context(settings), await signedIn(provider));
    },
  }) as Provider;
  return provider;
}
