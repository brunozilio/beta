import type { Image } from "./conversation";
import type { AnyHook, ToolContext } from "./hooks";
import type { Json, Metadata } from "./json";
import type { LanguageModel } from "./models";

export interface Extension {
  name: string;
  metadata: Metadata;
}


export interface ToolOutput {
  text: string;
  images?: Image[];
}


export interface Tool<A extends Json = Json> extends Extension {
  description: string;
  schema: Json;
  readOnly?: boolean;
  preview?(ctx: ToolContext, args: A): Promise<string | undefined>;
  run(ctx: ToolContext, args: A): Promise<string | ToolOutput>;
}


export interface Skill extends Extension {
  description: string;
  instructions: string;
  userInvocable?: boolean;
}


export interface Agent extends Extension {
  description: string;
  instructions: string;
  model: LanguageModel;
  tools?: Tool<any>[];
  skills?: Skill[];
  subagents?: Agent[];
  hooks?: AnyHook[];
  fork?: boolean;
  readOnly?: boolean;
}


export interface SessionRef {
  readonly id: string;
  readonly startedAt: number;
  readonly agent: AgentRef;
  metadata: Metadata;
}


export interface TurnRef {
  readonly number: number;
  readonly startedAt: number;
  readonly calls: number;
}


export interface AgentRef {
  thread: string;
  definition: Agent;
}


export interface Attempt {
  tool: string;
  args: Json;
  read_only: boolean;
  edits: boolean;
  paths: string[];
  root: string;
  skill: string | null;
}


export interface Past {
  tool: string;
  args: string;
  ok: boolean;
}


export interface Named {
  name: string;
  description: string;
}


export interface Room {
  used: number;
  window: number;
  compactAt: number | null;
}

