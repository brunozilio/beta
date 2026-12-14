import type { Json } from "./protocol";
import type { Block, Message, Outcome, Prompt } from "./conversation";
import type { ContextUsage, ModelCall } from "./usage";
import type { Attempt, Past, Reading, Extension, SessionRef, AgentRef, TurnRef } from "./extensions";
import type { LanguageModel } from "./models";
import type { Span } from "./telemetry";

/**
 * Every moment of the engine, and the channel's own. Each event has its input
 * and the value a hook may change (`update`); every hook answers the same
 * `HookResult`. A channel adds its events by merging into this interface:
 *
 *   declare module "@beta/sdk" {
 *     interface HookEvents { SessionNameSet: { input: { title: string }; update: never } }
 *   }
 *
 * and fires them with `ctx.fire` or `session.fire`.
 */
export interface HookEvents {
  /** A session opened or resumed. */
  SessionStart: { input: { resumed: boolean }; update: never };
  SessionEnd: { input: {}; update: never };
  /**
   * Builds an agent's system prompt: the core gives only the agent's instructions, with the
   * agents it may hand work to and its skills as data; hooks run in order, each given the last
   * one's text, and add the rest (the workspace, a style, the listings).
   */
  SystemPrompt: { input: { system: string; agents: Named[]; skills: Named[] }; update: { system: string } };
  /**
   * A message of the person, before it joins the conversation. `block` refuses it;
   * `messages` replaces earlier messages first (masking, a compaction when `room`
   * says the context is near its end: the core holds no threshold of its own).
   */
  UserPromptSubmit: { input: { prompt: Prompt; message: Message; room: Room }; update: { prompt: Prompt } };
  /**
   * A subagent about to start, with its thread id, the Agent call's arguments (the channel's
   * own options among them, `agentOptions`), the folder it works in and its starting messages
   * (a fork's conversation). `update`: what it is told, `root`, the folder it works in (a
   * worktree), or `report`: the agent ran elsewhere (a process the channel started), this is the
   * call's result and no `SubagentStop` follows. `block` refuses the call.
   */
  SubagentStart: { input: { agent: string; thread: string; task: string; fork: boolean; args: Json; root: string; messages: Message[] }; update: { prompt: string } | { root: string } | { report: string } };
  /** A subagent finished; `stopped` when the person stopped it. `update`: what its caller gets. */
  SubagentStop: { input: { agent: string; thread: string; ok: boolean; stopped: boolean; report: string; messages: Message[] }; update: { report: string } };
  /** Before each model call. `block` ends the turn with its reason to the person. */
  PreModelCall: { input: { calls: number }; update: never };
  /** The request on its way out, a copy: `update` changes what the model sees, never what is kept. */
  ModelRequest: { input: { system: string; messages: Message[] }; update: { system?: string; messages?: Message[] } };
  /**
   * Each piece of the answer as it streams, in order; `last` closes it.
   * `update`: `text` in its place, shown and kept, so a hook may hold a piece back and give it with the next;
   * `shown` in its place on screen only, the conversation keeping the model's own (a signed thinking stays valid).
   */
  ModelStream: { input: { kind: "text" | "thinking" | "tool_input"; text: string; last: boolean }; update: { text: string } | { shown: string } };
  /** After each model call: the assistant message as it joins the conversation (text, thinking, tool calls) and what it cost. */
  PostModelCall: { input: { reply: Message; call: ModelCall; stop: string | null }; update: never };
  /** The calls of one answer, before any runs: `update.groups` lists the ones that run together. One at a time without it. */
  PreToolBatch: { input: { calls: Attempt[] }; update: { groups: number[][] } };
  /**
   * Before a tool call: the session's hooks, then the agent's.
   * `block` refuses it and always wins; `confirm` asks the person;
   * `allow` runs it. With none of the three, the person is asked. `update`: its arguments.
   */
  PreToolUse: { input: { attempt: Attempt; past: Past[] }; update: { args: Json } };
  /** After a tool call: the result as it joins the conversation. `update`: its text. */
  PostToolUse: { input: { attempt: Attempt; past: Past; text: string; result: Block }; update: { text: string } };
  /** After each step of the main agent. */
  StepEnd: { input: Reading; update: never };
  /** The agent wants to stop. `block` sends it back to work with the reason. */
  Stop: { input: { answer: string }; update: never };
  /** The turn ended, the person's turn now: how, when it began, the approvals it asked, its first edit and every call it made. */
  TurnEnd: { input: { outcome: Outcome; beganMs: number; asked: number; firstEditMs: number | null; calls: ModelCall[] }; update: never };
  /**
   * The provider refused the turn as too long. Answer `messages`: the core
   * applies the replacement and sends the turn once more; with no answer the
   * turn fails as it is.
   */
  ContextFull: { input: { used: number; window: number }; update: never };
  /**
   * The person asked for a compaction (`/compact [focus]`). Answer `messages`
   * to replace the conversation, or `block` with the reason it failed; no
   * answer means there was nothing to compact.
   */
  Compact: { input: { focus: string; usage: ContextUsage }; update: never };
  /** Earlier messages were replaced (masking, a compaction, a rewind, a hook's `messages`): the whole conversation now, to save in place of the old one. */
  ConversationRewritten: { input: { messages: Message[]; by: string }; update: never };
  /**
   * Messages joined the main conversation: exactly those, in order, after each
   * finished step and at the end of the turn. Saving them as they come keeps a
   * conversation that resumes to the same bytes.
   */
  MessagesAppended: { input: { messages: Message[] }; update: never };
  /** The session waits for its person. `run` with a message wakes it. */
  Idle: { input: {}; update: never };
  /** The configuration: once when the session opens (`changed` false) and after every change (`changed` true, for the channel to write it). `block` says why it could not be kept. */
  SettingsSaved: { input: { config: Json; changed: boolean }; update: never };
  /** The person added a folder to this session's workspace. */
  FolderAdded: { input: { folder: string }; update: never };
}

/** An agent or a skill as the system prompt lists it. */
export interface Named {
  name: string;
  description: string;
}

/** What the last main call used, the model's window and the limit the model declares for compacting, if any. */
export interface Room {
  used: number;
  window: number;
  compactAt: number | null;
}

export type HookEvent = keyof HookEvents;

/**
 * Who started the work an event is about. Work a hook starts (`ctx.llm`,
 * `ctx.tool`, `ctx.fire`) goes through every hook of its events except the one
 * that started it, so a hook never calls itself without end.
 */
export type By = { kind: "agent"; thread: string } | { kind: "hook"; hook: string; event: HookEvent };

/**
 * What a hook answers. Every field is optional and means the same at every
 * event; answering nothing (`undefined`) changes nothing.
 */
export interface HookResult<E extends HookEvent = HookEvent> {
  /**
   * Text the model reads at this moment, added to what it gets next (the
   * message, the tool result). A reminder: "you changed files; run the tests".
   */
  context?: string;
  /** A line shown to the person on every screen of the session; the model never sees it. "Conversation compacted". */
  show?: string;
  /**
   * Stops what the event is about, with the reason: the tool call does not run
   * (`PreToolUse`), the message is not sent (`UserPromptSubmit`), the turn ends
   * (`PreModelCall`), the agent goes back to work (`Stop`). Wins over every
   * other answer of every hook.
   */
  block?: string;
  /** Asks the person yes or no before going on, with this reason; a no is a block. */
  confirm?: string;
  /** Goes on without asking the person. A block or a confirm of another hook still wins. */
  allow?: true;
  /**
   * Replaces messages of the conversation, from index `from` up to `to`, with
   * `with` (a summary, for a compaction). When several hooks of one event answer
   * it, the first one's wins (session hooks before the agent's, each list in its
   * order) and the others are dropped with a line on screen.
   */
  messages?: { from: number; to?: number; with: Message[] };
  /** Asks the engine to do something right after this moment: send a message, run a tool, start an agent. */
  run?: Work[];
  /**
   * A new value for what the event carries: another system prompt, other
   * arguments... see each event. Hooks run in order and each gets the value the
   * one before it answered.
   */
  update?: HookEvents[E]["update"];
}

export type Work =
  | { kind: "message"; text: string }
  | { kind: "tool"; tool: string; args: Json }
  | { kind: "agent"; agent: string; prompt: string };

/**
 * A hook that throws, or runs past its `timeout`, fails closed where it guards
 * (`PreToolUse`, `UserPromptSubmit`: the call or the message is blocked, with
 * the error as the reason) and open everywhere else (a line on screen, and the
 * work goes on as if it had answered nothing).
 */
export interface Hook<E extends HookEvent> extends Extension {
  event: E;
  /** Milliseconds it may take; 30,000 when absent. */
  timeout?: number;
  /** For `PreToolUse` and `PostToolUse`: only calls of these tools. */
  tools?: string[];
  /** Only the main agent's work, or only subagents'. */
  agents?: "main" | "subagents";
  run(ctx: HookContext, input: HookEvents[E]["input"]): HookResult<E> | void | Promise<HookResult<E> | void>;
}

export type AnyHook = { [E in HookEvent]: Hook<E> }[HookEvent];

/** Cancellation, shaped like the web's `AbortSignal`, which may be handed where one is asked. */
export interface Signal {
  readonly aborted: boolean;
  addEventListener(type: "abort", listener: () => void): void;
}

/** What a hook gets beside the event's input; a tool gets the same, plus its own few. */
export interface HookContext extends Context {
  /** This hook itself, to keep its own state in `self.metadata` between runs ("warnedAt": 3). */
  self: AnyHook;
}

/** What every hook and every tool gets, whatever the event. */
export interface Context {
  /** The session: its id, start, main agent and free `metadata`. */
  session: SessionRef;
  /** The turn under way: its number, start, model calls and spending so far. */
  turn: TurnRef;
  /** The agent the event is about: its thread (`main`, `explore-1`) and its definition (name, model, tools...). */
  agent: AgentRef;
  /** Who started the work: an agent, or another hook through `llm`, `tool` or `fire`. */
  by: By;
  /** The folder the session works in. */
  root: string;
  /** The telemetry span of this moment: add attributes, events or child spans to the trace. */
  span: Span;
  /** Aborted when the person interrupts (esc) or the agent is stopped; hand it on, stop early when it fires. */
  signal: Signal;
  /** The conversation so far. */
  messages(): Message[];
  /** The skills the agent loaded since the person's last message. */
  skills(): string[];
  /**
   * A question to a model, answered here: one request, one text back. For a
   * hook that needs a model's judgement: name the session, summarize for a
   * compaction, tell whether a command is dangerous, translate a note. The
   * answer never joins the conversation and the model gets no tools. It goes
   * through the core so the call is counted and traced under `label`, uses the
   * provider's credentials and passes the `ModelRequest` and `ModelStream`
   * hooks, so a secret stays hidden here too. `model`: the agent's when absent.
   * `prefix: "main"` sends `messages` under the main agent's own system prompt,
   * tools and cache key, so a request that starts with the conversation (or a
   * part of it) reads the provider's cache, as a compaction does; the hook
   * gives every message sent. It answers at every event, outside a turn too
   * (`SessionStart`, `Idle`, a channel's own), counted under `label` and left
   * out of the next message's usage. `shown` streams the answer to the
   * screens as the model writes it (a side question); otherwise nothing shows.
   */
  llm(request: { label: string; model?: LanguageModel; prefix?: "main" | "none"; shown?: boolean; system?: string; messages: Message[] }): Promise<string>;
  /** Whether the provider of the agent's model has a web search of its own. */
  searches(): boolean;
  /** A web search through that provider, with the session's sign-in; it fails when there is none. */
  search(query: string): Promise<{ title: string; url: string; snippet: string }[]>;
  /** Runs a tool now and waits for its result; the other hooks judge it like any call. */
  tool(name: string, args: Json): Promise<{ ok: boolean; text: string }>;
  /** The agent threads of this session that `continue` carries on: each one's id, agent and label. */
  threads(): { id: string; agent: string; label: string }[];
  /** Carries a thread of this session on with a message and waits for its report; how a channel's own tool (`SendMessage`) reaches another agent. */
  continue(thread: string, message: string): Promise<string>;
  /** Names the task the session works on: it goes on every model call the core accounts and on the spans; `null` forgets it. */
  setTask(task: string | null): void;
  /** Runs an agent apart, under the label `hook <agent>`, and waits for its answer; the hook that asked never hears of its work. */
  agent(name: string, prompt: string): Promise<string>;
  /** Fires an event, the engine's or one the channel declared (`SessionNameSet`), and waits for its hooks' answer. */
  fire<E extends HookEvent>(event: E, input: HookEvents[E]["input"]): Promise<HookResult<E>>;
}
