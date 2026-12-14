import type { Image } from "./conversation";
import type { AnyHook, ToolContext } from "./hooks";
import type { Json, Metadata } from "./json";
import type { LanguageModel } from "./models";

/** What every extension carries. */
export interface Extension {
  /** Its name, unique among its kind in a session. */
  name: string;
  /** Free fields the channel keeps on it; the core never reads them. */
  metadata: Metadata;
}


/** What a tool answers. */
export interface ToolOutput {
  /** What the model reads. */
  text: string;
  /** Images the model sees with it. */
  images?: Image[];
}


/** A tool an agent may call, run in the channel. */
export interface Tool<A extends Json = Json> extends Extension {
  /** What the model reads to decide when to call it. */
  description: string;
  /** The JSON Schema of its arguments. */
  schema: Json;
  /** Whether it only reads: the calls of a reply that all only read run at the same time. */
  readOnly?: boolean;
  /** What a call would do, shown before it runs and when the person is asked. */
  preview?(ctx: ToolContext, args: A): Promise<string | undefined>;
  /** Runs a call; a throw is a failed call whose message the model reads. */
  run(ctx: ToolContext, args: A): Promise<string | ToolOutput>;
}


/** Instructions an agent loads when the model or the person asks for them. */
export interface Skill extends Extension {
  /** What the model reads to decide when to load it. */
  description: string;
  /** What the agent reads once the skill is loaded. */
  instructions: string;
  /** Whether the person may load it themselves. */
  userInvocable?: boolean;
}


/** An agent: the main one the person talks to, or a subagent another hands work to. */
export interface Agent extends Extension {
  /** What an agent handing it work reads. */
  description: string;
  /** Its system prompt, before `SystemPrompt` hooks add the rest. */
  instructions: string;
  /** The model it runs on; a subagent on another provider than the session's is refused. */
  model: LanguageModel;
  /** The tools it may call. */
  tools?: Tool<any>[];
  /** The skills it may load. */
  skills?: Skill[];
  /** The agents it may hand work to; only the main agent hands work to others. */
  subagents?: Agent[];
  /** Its own hooks, run after the session's. */
  hooks?: AnyHook[];
  /** Whether it starts from a copy of the conversation, without the call that started it. */
  fork?: boolean;
  /** Whether it only reads: a call of a tool that does not is refused, whatever a hook answers. */
  readOnly?: boolean;
}


/** What a hook or a tool is told of the session. */
export interface SessionRef {
  /** The session's id. */
  readonly id: string;
  /** When it started, in milliseconds since the epoch. */
  readonly startedAt: number;
  /** The main agent. */
  readonly agent: AgentRef;
  /** The session's free fields: changed here, they become the session's when the hook or tool answers. */
  metadata: Metadata;
}


/** What a hook or a tool is told of the turn. */
export interface TurnRef {
  /** The turn's number in the session. */
  readonly number: number;
  /** When it started, in milliseconds since the epoch. */
  readonly startedAt: number;
  /** The model calls it made so far. */
  readonly calls: number;
}


/** The agent a hook or a tool runs for. */
export interface AgentRef {
  /** `main`, or a thread such as `explore-1`. */
  thread: string;
  /** The agent's definition. */
  definition: Agent;
}


/** A tool call about to run, as `PreToolUse` and `PreToolBatch` see it. */
export interface Attempt {
  /** The tool called. */
  tool: string;
  /** The call's arguments. */
  args: Json;
  /** Whether the tool only reads. */
  read_only: boolean;
  /** Whether it edits declared paths: true only for a tool that does not only read and declares at least one path, so a tool of this SDK, which declares none, gets false. */
  edits: boolean;
  /** The paths it declares, resolved through the channel's files so a link leaving the workspace shows. */
  paths: string[];
  /** The folder the agent works in. */
  root: string;
  /** The skill the tool belongs to, if any. */
  skill: string | null;
}


/** A call that already ran in this turn. */
export interface Past {
  /** The tool called. */
  tool: string;
  /** Its arguments as JSON text. */
  args: string;
  /** Whether it succeeded. */
  ok: boolean;
}


/** An agent or a skill, as `SystemPrompt` lists them. */
export interface Named {
  /** Its name. */
  name: string;
  /** Its description. */
  description: string;
}


/** How full the context is, as `UserPromptSubmit` sees it. */
export interface Room {
  /** The input of the last main call. */
  used: number;
  /** The model's window. */
  window: number;
  /** The limit the model declares for compacting, if any. */
  compact_at: number | null;
}
