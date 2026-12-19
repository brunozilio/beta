import type { Message, Prompt } from "./conversation";
import type { SessionEvent } from "./events";
import type { AgentRef, Attempt, Extension, Named, Past, Room, SessionRef, Tool, TurnRef } from "./extensions";
import type { Json } from "./json";
import type { LanguageModel } from "./models";
import type { Span } from "./telemetry";
import type { ModelCall } from "./usage";

/**
 * Every moment of the engine a hook listens to: what it is told (`input`) and the new value its `update` gives.
 * A channel adds its own events by merging into this interface, and fires them with `ctx.fire` or `session.fire`.
 */
export interface HookEvents {
  /** A session opened, or resumed (`resumed`). */
  SessionStart: { input: { resumed: boolean }; update: never };
  /** The session closes. */
  SessionEnd: { input: Record<string, never>; update: never };
  /** An agent's system prompt is built from its instructions, with the agents it may hand work to and its skills as data: `update.system` is the whole prompt (the workspace, a style, the listings). */
  SystemPrompt: { input: { system: string; agents: Named[]; skills: Named[] }; update: { system: string } };
  /** A message of the person, before it joins the conversation, with the `room` left: `block` refuses it, `messages` replaces earlier messages first (masking, or a compaction), `update.prompt` changes it. */
  UserPromptSubmit: { input: { prompt: { text: string }; message: Message; room: Room }; update: { prompt: Prompt | string } };
  /**
   * A subagent about to start in `thread`, with the `Agent` call's arguments (the channel's own options among them), its `root` and the `messages` it starts from (a fork's copy):
   * `update.prompt` is what it is told, `update.root` the folder it works in (a worktree), `update.report` means it ran elsewhere and is the call's result, with no `SubagentStop` after; `block` refuses the call.
   */
  SubagentStart: {
    input: { agent: string; thread: string; prompt: string; fork: boolean; args: Json; root: string; messages: Message[] };
    update: { prompt: string } | { root: string } | { report: string };
  };
  /** A subagent finished (`stopped` when the person stopped it, `kept` when its thread stays to carry on): `update.report` is what its caller gets. */
  SubagentStop: {
    input: { agent: string; thread: string; ok: boolean; stopped: boolean; kept: boolean; report: string; messages: Message[] };
    update: { report: string };
  };
  /** Before each model call, with the calls the run made so far: `block` ends the turn with its reason. */
  PreModelCall: { input: { calls: number }; update: never };
  /** The request on its way out, a copy: `update` changes what the model sees, never what is kept; `block` refuses the call. */
  ModelRequest: { input: { system: string; messages: Message[] }; update: { system?: string; messages?: Message[] } };
  /** Each piece of the answer in order, `last` closing a block: `update.text` replaces the piece shown and kept (empty holds it back for a later one), `update.shown` only the piece shown, so a signed thinking stays valid. */
  ModelStream: { input: { kind: "text" | "thinking" | "tool_input"; text: string; last: boolean }; update: { text: string } | { shown: string } };
  /** After each model call: the reply as it joins the conversation, its label, model, stop reason and the `call` to keep for the session's spend. */
  PostModelCall: { input: { label: string; model: string; reply: Message; call: ModelCall; stop: string }; update: never };
  /** The calls of one reply before any runs: `update.groups` lists, by index, the ones that run together, naming each call once; without it they run one at a time, or all at once when all only read. */
  PreToolBatch: { input: { calls: Attempt[] }; update: { groups: number[][] } };
  /** Before a call, with the calls already made: `block` refuses it and always wins, `confirm` asks the person, `allow` runs it; with none of the three the person is asked. `update.args` replaces its arguments: that pass stops, showing and running nothing, and every hook runs again on the call rebuilt from them; a change in that second pass refuses the call. `context` reaches the model with the call's result. */
  PreToolUse: { input: { attempt: Attempt; past: Past[] }; update: { args: Json } };
  /** After a call: `update.text` replaces the result the model reads. */
  PostToolUse: { input: { past: Past; text: string }; update: { text: string } };
  /** After each step of the main agent: a reading of the turn, the context, the tokens, the cost and the time. */
  StepEnd: {
    input: {
      turn: number;
      context: number;
      window: number | null;
      input: number;
      cached: number;
      output: number;
      cost: number | null;
      credits: number | null;
      elapsed_ms: number;
    };
    update: never;
  };
  /** The agent wants to stop with its `answer`: `block` sends it back to work with the reason. */
  Stop: { input: { answer: string }; update: never };
  /** The turn ended: how, when it began, the approvals asked, its first edit and every call it made. */
  TurnEnd: {
    input: { outcome: { text: string; ended: string }; began_ms: number; asked: number; first_edit_ms: number | null; calls: ModelCall[] };
    update: never;
  };
  /** The provider refused the turn as too long: `messages` is applied and the turn sent once more; no answer fails it. */
  ContextFull: { input: { used: number; window: number }; update: never };
  /** The person asked for a compaction, with a `focus`: `messages` replaces the conversation, `block` says why it failed, no answer means nothing to compact. */
  Compact: { input: { focus: string; window: number }; update: never };
  /** Earlier messages were replaced (`by` names what did): the whole conversation, to save in place of the old one. */
  ConversationRewritten: { input: { messages: Message[]; by: string }; update: never };
  /** Messages joined the main conversation, exactly those, after each step and at the end of the turn: saving them as they come keeps a conversation that resumes to the same bytes. */
  MessagesAppended: { input: { messages: Message[] }; update: never };
  /** The session waits for its person: `run` with a message wakes it. */
  Idle: { input: Record<string, never>; update: never };
  /** The configuration, once when the session opens (`changed` false) and after every change (`changed` true, for the channel to write). */
  SettingsSaved: { input: { config: Json; changed: boolean }; update: never };
  /** A folder joined the session's workspace. */
  FolderAdded: { input: { folder: string }; update: never };
}

/** The name of a hook event. */
export type HookEvent = keyof HookEvents;

/** Who started the work an event is about: an agent's thread, or the hook (and its event) whose work this is. */
export type By = { kind: "agent"; thread: string } | { kind: "hook"; hook: string; event: string };

/** Work a hook asks for right after the moment it answers. */
export type Work =
  /** A message, as if the person sent it. */
  | { kind: "message"; text: string }
  /** A tool call, judged like any other. */
  | { kind: "tool"; tool: string; args: Json }
  /** An agent run with a prompt. */
  | { kind: "agent"; agent: string; prompt: string };

/** A hook's answer. Every field means the same at every event, and every field may be left out. */
export interface HookResult<E extends HookEvent = HookEvent> {
  /** Text the model reads with what it gets next; the answers of every hook add up. */
  context?: string;
  /** A line on every screen that the model never sees; the answers of every hook add up. */
  show?: string;
  /** Stops what the event is about, with the reason; wins over every other answer and stops the hooks after it. */
  block?: string;
  /** Asks the person yes or no, with these words; a no is a block. The first hook's wins. */
  confirm?: string;
  /** Goes on without asking the person, unless another hook blocks or confirms. */
  allow?: true;
  /** Replaces the messages `from` up to `to` (the end when left out) with `with`; the first hook's wins, and it is refused when it would leave a tool result without its call. */
  messages?: { from: number; to?: number; with: Message[] };
  /** Work right after this moment: a message, a tool call or an agent. */
  run?: Work[];
  /** The event's new value, handed to the next hook. */
  update?: HookEvents[E]["update"];
}

/** Aborted when the person interrupts. */
export interface Signal {
  /** Whether the person interrupted. */
  readonly aborted: boolean;
  /** Calls `listener` when the person interrupts. */
  addEventListener(type: "abort", listener: () => void): void;
}

/** What a hook or a tool is told, and how it reaches the core back. */
export interface Context {
  /** The session. */
  session: SessionRef;
  /** The turn under way. */
  turn: TurnRef;
  /** The agent this runs for. */
  agent: AgentRef;
  /** Who started the work this is about. */
  by: By;
  /** The folder the agent works in. */
  root: string;
  /** The engine's span of this moment (the message's or the subagent's), to open spans beneath it. */
  span: Span;
  /** Aborted when the person interrupts. */
  signal: Signal;
  /** The main conversation so far. */
  messages(): Message[];
  /** The skills loaded since the person's last message. */
  skills(): string[];
  /**
   * One model call answered here, without tools, counted and traced under its `label` and passing the `ModelRequest` and `ModelStream` hooks.
   * `prefix: "main"` sends it under the main agent's own system prompt, tools and cache key, as a compaction does; `shown` streams it to the screens.
   */
  llm(request: { label: string; model?: LanguageModel; prefix?: "main" | "none"; shown?: boolean; system?: string; messages: Message[] }): Promise<string>;
  /** Whether the agent's provider has a web search. */
  searches(): Promise<boolean>;
  /** A web search through the agent's provider. */
  search(query: string): Promise<{ title: string; url: string; snippet: string }[]>;
  /** A tool call, judged by the hooks like any other. */
  tool(name: string, args: Json): Promise<{ ok: boolean; text: string }>;
  /** An agent run apart, under the label `hook <agent>`; answers its report. */
  runAgent(name: string, prompt: string): Promise<string>;
  /** The agent threads the session keeps. */
  threads(): Promise<{ id: string; agent: string; label: string }[]>;
  /** Carries a kept thread on with a message; answers its report. */
  continue(thread: string, message: string): Promise<string>;
  /** Names the task every call and span is accounted to; null clears it. */
  setTask(task: string | null): Promise<void>;
  /** Fires a channel's own event through the engine's hooks, the one asking left out, and answers what they said; a name the engine fires itself is refused. */
  fire(event: string, input: Json): Promise<HookResult>;
}

/** What a hook is told. */
export interface HookContext extends Context {
  /** The hook running. */
  self: AnyHook;
}

/** What a tool is told. */
export interface ToolContext extends Context {
  /** The tool running. */
  self: Tool<any>;
  /** What the tool printed so far, a `running` event for the channel's own screen, by design: it never crosses to the engine. */
  printed(text: string): void;
  /** A channel's own `custom` event for its own screen, by design: it never crosses to the engine; `fire` is how an event reaches the engine's hooks. */
  emit(event: Extract<SessionEvent, { type: "custom" }>): void;
}

/** A hook: what it listens to and what it answers. */
export interface Hook<E extends HookEvent> extends Extension {
  /** The event it listens to. */
  event: E;
  /** Milliseconds it may run, 30,000 by default; past it the hook fails, closed where it guards (`PreToolUse`, `UserPromptSubmit`) and open elsewhere. */
  timeout?: number;
  /** The tools it keeps to, at the tool events. */
  tools?: string[];
  /** Whether it keeps to the main agent or its subagents; both when left out. */
  agents?: "main" | "subagents";
  /** Answers the event; nothing means no opinion. A throw is a failed hook. */
  run(ctx: HookContext, input: HookEvents[E]["input"]): HookResult<E> | void | Promise<HookResult<E> | void>;
}

/** A hook of any event. */
export type AnyHook = { [E in HookEvent]: Hook<E> }[HookEvent];
