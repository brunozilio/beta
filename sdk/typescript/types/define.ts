import type { Json } from "./protocol";
import type { Agent, Skill, Tool, Style, Metadata } from "./extensions";
import type { Hook, HookEvent } from "./hooks";
import type { Provider, ProviderDefinition, Credentials } from "./provider";
import type { Engine, EngineOptions } from "./engine";

/** `metadata` may be left out at definition; the factory starts it as `{}`. */
type Defined<T extends { metadata: Metadata }> = Omit<T, "metadata"> & { metadata?: Metadata };

/** Factories that check the shape where it was written, not at the first turn. */
export declare function defineTool<A extends Json>(tool: Defined<Tool<A>>): Tool<A>;
export declare function defineAgent(agent: Defined<Agent>): Agent;
export declare function defineSkill(skill: Defined<Skill>): Skill;
export declare function defineStyle(style: Defined<Style>): Style;
export declare function defineHook<E extends HookEvent>(hook: Defined<Hook<E>>): Hook<E>;
export declare function defineProvider(definition: ProviderDefinition): ProviderDefinition;

export declare function createProvider(definition: ProviderDefinition, options: { credentials: Credentials; settings?: Record<string, string> }): Provider;
export declare function createEngine(options: EngineOptions): Promise<Engine>;
