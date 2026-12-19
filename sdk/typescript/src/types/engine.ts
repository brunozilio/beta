import type { Message, Outcome, Prompt } from "./conversation";
import type { Handlers, SessionEvent } from "./events";
import type { Agent, Skill } from "./extensions";
import type { AnyHook, HookResult } from "./hooks";
import type { Json, Metadata } from "./json";
import type { Model } from "./models";
import type { Ports } from "./ports";
import type { Span, Telemetry } from "./telemetry";
import type { ContextUsage, ModelCall, Spend } from "./usage";
import type { Worker, WorkerOptions } from "../flow/types";


/** The engine's answer to `hello`. */
export interface Welcome {
  /** The session protocol it speaks. */
  protocol: number;
  /** The engine program's name, version and build. */
  engine: { name: string; version: string; build: string };
  /** Its home folder, where its log goes. */
  home: string;
}


/** How `createEngine` starts the engine. */
export interface EngineOptions {
  /** The `<name>-engine` program to start; else the `<NAME>_BINARY` variable, else the platform package, else `<name>-engine` on the `PATH`. */
  binary?: string;
  /** Where the engine keeps its log; `<NAME>_HOME` for it. */
  home?: string;
  /** Variables added to the engine's environment. */
  env?: Record<string, string>;
  /** The ports provider definitions use; Node's by default. */
  ports?: Ports;
  /** Where the engine posts its spans; none are recorded without it. */
  telemetry?: Telemetry;
  /** The channel's name and version, told to the engine. */
  client?: { name: string; version: string };
}


/** The `Agent` tool as the channel writes it. */
export interface AgentTool {
  /** Its description, in place of the engine's own. */
  description?: string;
  /** Arguments the channel adds, for its own `SubagentStart` hooks to read (`run_in_background`, `isolation`). */
  options?: { name: string; schema: Json; description: string; required?: boolean }[];
}

/** What a session opens with. */
export interface SessionOptions {
  /** The session's id; made by the SDK when left out. */
  id?: string;
  /** The conversation, calls, folders and metadata the channel saved, to start from. */
  resume?: { messages: Message[]; calls?: ModelCall[]; folders?: string[]; metadata?: Metadata; startedAt?: number };
  /** The session's configuration: `model`, `effort` and the sections the channel reads back, fired with `SettingsSaved`. */
  config?: Json;
  /** The `Agent` tool's description and the options the channel adds to it. */
  agentTool?: AgentTool;
  /** The folder the session works in, given to every tool and hook. */
  root: string;
  /** The main agent; every subagent it reaches, their tools, skills, hooks and providers are declared with it. */
  agent: Agent;
  /** The session's hooks, run before any agent's own. */
  hooks?: AnyHook[];
  /** What the engine asks the channel; without `approve` the session is unattended. */
  handlers?: Handlers;
}


/** One message of the person and the turn it starts: the stream of its events, and the promise of its outcome. */
export interface Turn extends AsyncIterable<SessionEvent>, PromiseLike<Outcome> {
  /** Stops the turn at its next check; its outcome says `cancelled`. */
  cancel(): void;
}


/** A subagent run apart from code, as `session.assign` runs it. */
export interface Assignment {
  /** The thread id it runs under, such as the one a `SubagentStart` hook was told. */
  thread: string;
  /** A subagent of the main agent. */
  agent: Agent;
  /** What it is told. */
  prompt: string;
  /** The label screens show; the agent's name when left out. */
  label?: string;
  /** The messages it starts from (a fork's copy); none when left out. */
  history?: Message[];
  /** The folder it works in; the session's when left out. */
  root?: string;
  /** The model it runs on, named as an agent names one; its own when left out. */
  model?: string;
  /** Its effort; its own when left out. */
  effort?: string;
}


/** The session's agent threads, reached from code. */
export interface Agents {
  /** Runs a subagent in a thread of its own, kept to carry on; answers the thread and its report. */
  run(agent: Agent, prompt: string, label?: string): Promise<{ thread: string; report: string }>;
  /** Carries a kept thread on with what it already knows; answers its report. */
  continue(thread: string, message: string): Promise<string>;
  /** Stops one thread at its next check, the rest of the turn going on. */
  stop(thread: string): void;
  /** Hands the text to a working thread after its next tool call. */
  tell(thread: string, text: string): void;
  /** The threads started so far, and how each stands. */
  threads(): { id: string; agent: string; state: "running" | "done" | "failed" | "stopped" }[];
  /** Loads a skill for the next message, as if the person had loaded it. */
  skill(skill: Skill): Promise<void>;
}


/** A session open in the engine, the only thing a channel talks to. */
export interface Session {
  /** The session's id, the channel's or one the SDK made. */
  readonly id: string;
  /** When it started, in milliseconds since the epoch. */
  readonly startedAt: number;
  /** The session's free fields, sent to the engine before each turn and changed by hooks and tools. */
  metadata: Metadata;
  /** The conversation, kept by the SDK's own `MessagesAppended` and `ConversationRewritten` hooks. */
  messages(): Message[];
  /** Sends a message of the person and starts the turn. */
  send(prompt: string | Prompt): Turn;
  /** Starts a turn with no words from the person. */
  wake(text: string): Turn;
  /** Stops the turn under way. */
  cancel(): void;
  /** Compacts the conversation: fires `Compact` with the `focus`, and a hook's `messages` replace the conversation. False when no hook answered with them; a hook's `block` rejects with its reason. */
  compact(focus?: string): Promise<boolean>;
  /** Says the session waits for its person: fires `Idle`, and is true when a hook asked for a message (`run`), which the next `wake` carries. */
  waiting(): Promise<boolean>;
  /** Adds a folder to the workspace, firing `FolderAdded`; false when it was there. */
  addFolder(folder: string): boolean;
  /** The folders added. */
  folders(): string[];
  /** The models a provider of the session lists now. */
  relist(provider: string): Promise<Model[]>;
  /** The agent threads, reached from code. */
  agents: Agents;
  /** Runs a subagent apart, under a thread id, history, folder, model and effort the channel gives, without keeping it; answers its report. How a channel runs a background agent in an engine of its own. */
  assign(assignment: Assignment): Promise<string>;
  /** Replaces the main agent from the next turn; its tools, skills, subagents and provider must have been declared when the session opened. */
  setAgent(agent: Agent): Promise<void>;
  /** Names the task every call and span is accounted to; null clears it. */
  setTask(task: string | null): Promise<void>;
  /** Fires a channel's own event through the session's hooks and answers what they said; a name the engine fires itself is refused. */
  fire(event: string, input: Json): Promise<HookResult>;
  /** What the session spent, from the calls `PostModelCall` gave. */
  spend(): Spend;
  /** The main agent's context after its last model call. */
  context(): ContextUsage;
  /** Listens to every event of the session; returns what stops listening. */
  on(listener: (event: SessionEvent) => void): () => void;
  /** Closes the session, firing `SessionEnd` and exporting its spans. */
  close(): Promise<void>;
}


/** The engine, running. */
export interface Engine {
  /** What the engine answered to `hello`. */
  readonly welcome: Welcome;
  /** Opens a span in a trace of its own, exported when the engine closes. */
  span(name: string, attributes?: Record<string, string | number | boolean>): Span;
  /** Opens a session. */
  session(options: SessionOptions): Promise<Session>;
  /** Starts a worker that runs durable workflows, on an engine process of its own speaking the run protocol (`<name>-engine --runs`). */
  worker(options: WorkerOptions): Promise<Worker>;
  /** Closes every session and every worker and stops the engine. */
  close(): Promise<void>;
}
