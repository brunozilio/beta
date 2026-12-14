import type { Transport, Welcome } from "./protocol";
import type { Message, Outcome, Prompt } from "./conversation";
import type { SessionEvent } from "./events";
import type { Handlers } from "./interaction";
import type { Ports } from "./ports";
import type { Agent, Metadata } from "./extensions";
import type { AnyHook } from "./hooks";
import type { Spend, ContextUsage } from "./usage";
import type { Telemetry } from "./telemetry";

/** The engine holds only what is the same for every session: its ports and telemetry. */
export interface EngineOptions {
  transport?: Transport;
  ports: Ports;
  telemetry?: Telemetry;
}

export interface Engine {
  readonly welcome: Welcome;
  /** Spans of the channel's own outside any session (a sign-in, a sync), on the same trace exporter. */
  span(name: string, attributes?: Record<string, string | number | boolean>): import("./telemetry").Span;
  session(options: SessionOptions): Promise<Session>;
  close(): Promise<void>;
}

export interface SessionOptions {
  /** A new id when absent. */
  id?: string;
  /** To resume: the conversation, the calls already made, the folders it had and the metadata the channel saved. */
  resume?: { messages: Message[]; calls?: import("./usage").ModelCall[]; folders?: string[]; metadata?: Metadata; startedAt?: number };
  /** The person's configuration, as the channel keeps it; the session fires `SettingsSaved` with `changed` for the channel to write it back. */
  config?: import("./protocol").Json;
  root: string;
  /** The agent the person talks to; its subagents, tools, skills and models come with it. */
  agent: Agent;
  /**
   * Options the channel adds to the `Agent` tool (`run_in_background`, `isolation`), read by
   * its own `SubagentStart` hooks from the call's `args`.
   */
  agentOptions?: { name: string; schema: import("./protocol").Json; description: string; required?: boolean }[];
  /** Hooks for every agent of the session, run before the agent's own. */
  hooks?: AnyHook[];
  handlers?: Handlers;
}

export interface Session {
  readonly id: string;
  readonly startedAt: number;
  /** Free fields of the session; the channel saves them where it saves the conversation. */
  metadata: Metadata;
  messages(): Message[];

  send(prompt: string | Prompt): Turn;
  /** A turn with no words from the person (an `Idle` hook decided it). */
  wake(text: string): Turn;
  cancel(): void;

  /**
   * Runs one agent alone on this session from its starting messages, for a channel that
   * started a process for a background agent; its events reach this session's listeners
   * and its report comes back.
   */
  assign(assignment: { thread: string; agent: string; label: string; prompt: string; history?: Message[]; root?: string; model?: string; effort?: string }): Promise<string>;
  /** Names the task the session works on, for the accounting and the spans; `null` forgets it. */
  setTask(task: string | null): void;

  /** Replaces the main agent (another model, more tools); the conversation stays. */
  setAgent(agent: Agent): void;
  /** A folder outside the workspace for this session: fires `FolderAdded` once; the channel checks it first. */
  addFolder(folder: string): boolean;
  folders(): string[];
  /** Forgets the models listed for a provider and lists them again through its credentials (after the channel signed in). */
  relist(provider: string): Promise<import("./models").Model[]>;

  agents: Agents;
  /** Fires an event, the engine's or the channel's own, through the session's hooks. */
  fire<E extends import("./hooks").HookEvent>(event: E, input: import("./hooks").HookEvents[E]["input"]): Promise<import("./hooks").HookResult<E>>;

  spend(): Spend;
  context(): ContextUsage;
  on(listener: (event: SessionEvent) => void): () => void;
  close(): Promise<void>;
}

/** A turn is both a stream of events and a promise of its end. */
export interface Turn extends AsyncIterable<SessionEvent>, PromiseLike<Outcome> {
  cancel(): void;
}

/** The `Agent` and `Skill` tools, also callable from code. */
export interface Agents {
  run(agent: Agent, prompt: string): Promise<{ thread: string; report: string }>;
  /** Carries a thread on. */
  continue(thread: string, message: string): Promise<string>;
  stop(thread: string): void;
  /** A line to a running agent, handed to it as it is after its next tool call: the channel writes any note around it. */
  tell(thread: string, text: string): void;
  threads(): { id: string; agent: string; state: "running" | "done" | "failed" | "stopped"; tokens: number }[];
  /** Loads a skill: its allowed tools hold until the next message. */
  skill(skill: import("./extensions").Skill, args?: string): void;
}
