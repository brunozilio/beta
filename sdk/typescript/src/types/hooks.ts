import type { Message, Prompt } from "./conversation";
import type { SessionEvent } from "./events";
import type { AgentRef, Attempt, Extension, Named, Past, Room, SessionRef, Tool, TurnRef } from "./extensions";
import type { Json } from "./json";
import type { LanguageModel } from "./models";
import type { Span } from "./telemetry";
import type { ModelCall } from "./usage";

export interface HookEvents {
  SessionStart: { input: { resumed: boolean }; update: never };
  SessionEnd: { input: Record<string, never>; update: never };
  SystemPrompt: { input: { system: string; agents: Named[]; skills: Named[] }; update: { system: string } };
  UserPromptSubmit: { input: { prompt: { text: string }; message: Message; room: Room }; update: { prompt: Prompt | string } };
  SubagentStart: {
    input: { agent: string; thread: string; task: string; fork: boolean; args: Json; root: string; messages: Message[] };
    update: { prompt: string } | { root: string } | { report: string };
  };
  SubagentStop: { input: { agent: string; thread: string; ok: boolean; stopped: boolean; kept: boolean; report: string; messages: Message[] }; update: { report: string } };
  PreModelCall: { input: { calls: number }; update: never };
  ModelRequest: { input: { system: string; messages: Message[] }; update: { system?: string; messages?: Message[] } };
  ModelStream: { input: { kind: "text" | "thinking" | "tool_input"; text: string; last: boolean }; update: { text: string } | { shown: string } };
  PostModelCall: { input: { label: string; model: string; reply: Message; call: ModelCall; stop: string }; update: never };
  PreToolBatch: { input: { calls: Attempt[] }; update: { groups: number[][] } };
  PreToolUse: { input: { attempt: Attempt; past: Past[] }; update: { args: Json } };
  PostToolUse: { input: { past: Past; text: string }; update: { text: string } };
  StepEnd: {
    input: { turn: number; context: number; window: number | null; input: number; cached: number; output: number; cost: number | null; credits: number | null; elapsed_ms: number };
    update: never;
  };
  Stop: { input: { answer: string }; update: never };
  TurnEnd: { input: { outcome: { text: string; ended: string }; beganMs: number; asked: number; firstEditMs: number | null; calls: ModelCall[] }; update: never };
  ContextFull: { input: { used: number; window: number }; update: never };
  Compact: { input: { focus: string; usage: { window: number } }; update: never };
  ConversationRewritten: { input: { messages: Message[]; by: string }; update: never };
  MessagesAppended: { input: { messages: Message[] }; update: never };
  Idle: { input: Record<string, never>; update: never };
  SettingsSaved: { input: { config: Json; changed: boolean }; update: never };
  FolderAdded: { input: { folder: string }; update: never };
}


export type HookEvent = keyof HookEvents;


export type By = { kind: "agent"; thread: string } | { kind: "hook"; hook: string; event: string };


export type Work =
  | { kind: "message"; text: string }
  | { kind: "tool"; tool: string; args: Json }
  | { kind: "agent"; agent: string; prompt: string };


export interface HookResult<E extends HookEvent = HookEvent> {
  context?: string;
  show?: string;
  block?: string;
  confirm?: string;
  allow?: true;
  messages?: { from: number; to?: number; with: Message[] };
  run?: Work[];
  update?: HookEvents[E]["update"];
}


export interface Signal {
  readonly aborted: boolean;
  addEventListener(type: "abort", listener: () => void): void;
}


export interface Context {
  session: SessionRef;
  turn: TurnRef;
  agent: AgentRef;
  by: By;
  root: string;
  span: Span;
  signal: Signal;
  messages(): Message[];
  skills(): string[];
  llm(request: { label: string; model?: LanguageModel; prefix?: "main" | "none"; shown?: boolean; system?: string; messages: Message[] }): Promise<string>;
  searches(): Promise<boolean>;
  search(query: string): Promise<{ title: string; url: string; snippet: string }[]>;
  tool(name: string, args: Json): Promise<{ ok: boolean; text: string }>;
  runAgent(name: string, prompt: string): Promise<string>;
  threads(): Promise<{ id: string; agent: string; label: string }[]>;
  continue(thread: string, message: string): Promise<string>;
  setTask(task: string | null): Promise<void>;
  fire<E extends HookEvent>(event: E, input: HookEvents[E]["input"]): Promise<HookResult<E>>;
}


export interface HookContext extends Context {
  self: AnyHook;
}


export interface ToolContext extends Context {
  self: Tool<any>;
  printed(text: string): void;
  emit(event: Extract<SessionEvent, { type: "custom" }>): void;
}


export interface Hook<E extends HookEvent> extends Extension {
  event: E;
  timeout?: number;
  tools?: string[];
  agents?: "main" | "subagents";
  run(ctx: HookContext, input: HookEvents[E]["input"]): HookResult<E> | void | Promise<HookResult<E> | void>;
}


export type AnyHook = { [E in HookEvent]: Hook<E> }[HookEvent];

