import type { Message, Outcome, Prompt } from "./conversation";
import type { Handlers, SessionEvent } from "./events";
import type { Agent, Skill } from "./extensions";
import type { AnyHook, HookEvent, HookEvents, HookResult } from "./hooks";
import type { Json, Metadata } from "./json";
import type { Model } from "./models";
import type { Ports } from "./ports";
import type { Span, Telemetry } from "./telemetry";
import type { ContextUsage, ModelCall, Spend } from "./usage";

export type Transport =
  | { kind: "stdio"; binary?: string; home?: string; env?: Record<string, string> }
  | { kind: "websocket"; url: string; key: string };


export interface Welcome {
  protocol: number;
  engine: { name: string; version: string; build: string };
  home: string;
  problems: string[];
}


export interface EngineOptions {
  transport?: Transport;
  ports?: Ports;
  telemetry?: Telemetry;
  client?: { name: string; version: string };
}


export interface AgentTool {
  description?: string;
  options?: { name: string; schema: Json; description: string; required?: boolean }[];
}

export interface SessionOptions {
  id?: string;
  resume?: { messages: Message[]; calls?: ModelCall[]; folders?: string[]; metadata?: Metadata; startedAt?: number };
  config?: Json;
  agentTool?: AgentTool;
  root: string;
  agent: Agent;
  hooks?: AnyHook[];
  handlers?: Handlers;
}


export interface Turn extends AsyncIterable<SessionEvent>, PromiseLike<Outcome> {
  cancel(): void;
}


export interface Assignment {
  thread: string;
  agent: Agent;
  prompt: string;
  label?: string;
  history?: Message[];
  root?: string;
  model?: string;
  effort?: string;
}


export interface Agents {
  run(agent: Agent, prompt: string, label?: string): Promise<{ thread: string; report: string }>;
  continue(thread: string, message: string): Promise<string>;
  stop(thread: string): void;
  tell(thread: string, text: string): void;
  threads(): { id: string; agent: string; state: "running" | "done" | "failed" | "stopped" }[];
  skill(skill: Skill): Promise<void>;
}


export interface Session {
  readonly id: string;
  readonly startedAt: number;
  metadata: Metadata;
  messages(): Message[];
  send(prompt: string | Prompt): Turn;
  wake(text: string): Turn;
  cancel(): void;
  addFolder(folder: string): boolean;
  folders(): string[];
  relist(provider: string): Promise<Model[]>;
  agents: Agents;
  assign(assignment: Assignment): Promise<string>;
  setAgent(agent: Agent): Promise<void>;
  setTask(task: string | null): Promise<void>;
  fire<E extends HookEvent>(event: E, input: HookEvents[E]["input"]): Promise<HookResult<E>>;
  fire(event: string, input: Json): Promise<HookResult>;
  spend(): Spend;
  context(): ContextUsage;
  on(listener: (event: SessionEvent) => void): () => void;
  close(): Promise<void>;
}


export interface Engine {
  readonly welcome: Welcome;
  span(name: string, attributes?: Record<string, string | number | boolean>): Span;
  session(options: SessionOptions): Promise<Session>;
  close(): Promise<void>;
}
