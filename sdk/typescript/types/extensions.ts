import type { Json } from "./protocol";
import type { Image } from "./conversation";
import type { SessionEvent } from "./events";
import type { LanguageModel } from "./models";
import type { AnyHook, By, Context } from "./hooks";
import type { Spent } from "./usage";

/**
 * Free fields any extension carries, to keep its own state. Given at
 * definition and changed or added while the session runs; JSON, so a channel
 * can save them. The core never reads them.
 */
export type Metadata = Record<string, Json>;

/** What every extension has. `define*` fills `metadata` with `{}` when absent. */
export interface Extension {
  name: string;
  metadata: Metadata;
}

/** `sdk::Tool`. Bash, Read, Write, Edit: the channel decides where they run. */
export interface Tool<A extends Json = Json> extends Extension {
  description: string;
  /** JSON Schema of the arguments. */
  schema: Json;
  preview?(ctx: ToolContext, args: A): Promise<string | undefined>;
  run(ctx: ToolContext, args: A): Promise<string | ToolOutput>;
}

export interface ToolOutput {
  text: string;
  images?: Image[];
}

/** What a tool gets: everything a hook gets, with itself as `self`, and ways to show its progress. */
export interface ToolContext extends Context {
  /** The tool running, to reach its own `metadata`. */
  self: Tool<any>;
  /** Live output while it runs, shown as `running`. */
  printed(text: string): void;
  /** An event of the channel's own, carried to every screen of the session. */
  emit(event: Extract<SessionEvent, { type: "custom" }>): void;
}

/** The session as an extension sees it. */
export interface SessionRef {
  readonly id: string;
  /** When it opened, in milliseconds since the epoch; a resumed session keeps its first opening. */
  readonly startedAt: number;
  /** The agent the person talks to, even when the event is about a subagent. */
  readonly agent: AgentRef;
  /** Free fields of the session, read and written by hooks and tools. */
  metadata: Metadata;
}

/** The turn under way: from a message of the person (or a wake) to the end of the answer. */
export interface TurnRef {
  /** 1 for the session's first turn, counting resumed ones. */
  readonly number: number;
  readonly startedAt: number;
  /** Model calls made in this turn so far, by every agent. */
  readonly calls: number;
  /** What this turn has cost so far: tokens, time, money or credits. */
  readonly spent: Spent;
}

/** An agent at work: its definition and the thread it runs in (`main`, `explore-1`). */
export interface AgentRef {
  thread: string;
  definition: Agent;
}

/**
 * `sdk::Agent`. A session runs one main agent; a subagent has the same shape.
 * Everything it uses is an instance, so a missing piece fails where it is written.
 */
export interface Agent extends Extension {
  description: string;
  instructions: string;
  model: LanguageModel;
  tools?: Tool<any>[];
  skills?: Skill[];
  /** The agents it may hand tasks to with the `Agent` tool. */
  subagents?: Agent[];
  /** Hooks for this agent's own work, after the session's. */
  hooks?: AnyHook[];
  /**
   * Starts with a copy of its caller's conversation instead of only its task,
   * so it knows everything said so far (a fork). Off: it gets the task alone.
   */
  fork?: boolean;
}

/** `sdk::Skill`: instructions an agent loads when it needs them. */
export interface Skill extends Extension {
  description: string;
  instructions: string;
  userInvocable?: boolean;
}

/** One tool call about to run. */
export interface Attempt {
  session: SessionRef;
  agent: AgentRef;
  tool: string;
  args: Json;
  root: string;
  /** Who asked for the call: an agent, or a hook through `ctx.tool`. */
  by: By;
}

/** An earlier call of the same message. */
export interface Past {
  tool: string;
  args: string;
  ok: boolean;
}

/** `sdk::Style`. */
export interface Style extends Extension {
  description: string;
  instructions: string;
  reminder?: string;
}

/** The input of `StepEnd`. */
export interface Reading {
  turn: number;
  context: number;
  window: number | null;
  input: number;
  cached: number;
  output: number;
  cost: number | null;
  credits: number | null;
  elapsed_ms: number;
}
