export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export type Metadata = Record<string, Json>;

export type Role = "user" | "assistant";

export interface Image {
  media_type: string;
  data: string;
}

export type Block =
  | { type: "text"; text: string }
  | { type: "reminder"; text: string }
  | { type: "image"; image: Image }
  | { type: "tool_use"; id: string; name: string; input: Json }
  | { type: "tool_result"; id: string; content: string; is_error: boolean; images: Image[] | null }
  | { type: "thinking"; text: string; payload: string | null; origin: string | null }
  | { type: "native"; origin: string; item: Json };

export interface Message {
  role: Role;
  blocks: Block[];
}

export interface Prompt {
  text: string;
  images?: Image[];
  extra?: string;
}

export interface Outcome {
  text: string;
  input: number;
  output: number;
  ended: "done" | "cancelled" | "stopped" | "error";
}

export interface Capabilities {
  reasoning: boolean;
  adaptive_thinking: boolean;
  max_output_tokens: number | null;
  auto_compact_token_limit: number | null;
  reasoning_levels: string[];
  endpoints: string[];
  complete: boolean;
}

export interface Model {
  id: string;
  label: string;
  provider: string;
  window: number | null;
  capabilities: Capabilities | null;
}

export type Effort = "minimal" | "low" | "medium" | "high" | "xhigh" | "max";

export interface LanguageModel {
  readonly id: string;
  readonly provider: Provider;
  readonly effort: Effort;
  metadata: Metadata;
  describe(): Promise<Model>;
  with(options: { effort?: Effort }): LanguageModel;
}

export type Headers = [string, string][];

export interface Reply {
  status: number;
  body: string;
}

export interface Head {
  status: number;
  headers: Headers;
}

export interface Http {
  get(url: string, headers: Headers): Promise<Reply>;
  post(url: string, headers: Headers, body: string, seconds?: number): Promise<Reply>;
  stream(url: string, headers: Headers, body: string, chunk: (head: Head, bytes: Uint8Array) => boolean, seconds?: number): Promise<Head>;
}

export interface Clock {
  nowMs(): number;
  sleep(seconds: number): Promise<void>;
}

export interface Random {
  token(length: number): string;
  uuid(): string;
}

export interface Ports {
  http: Http;
  clock: Clock;
  random: Random;
}

export interface Config {
  api_key: string;
  base_url: string;
  method: string;
  auth: {
    access_token: string;
    refresh_token: string;
    account_id: string;
    expires_at: string | null;
    email: string | null;
    subject: string | null;
    client: Json | null;
  } | null;
}

export interface Credentials {
  get(): Promise<Config | null>;
  put(config: Config): Promise<void>;
}

export interface ProviderContext {
  http: Http;
  clock: Clock;
  random: Random;
  settings: Record<string, string>;
  platform: { os: string; arch: string };
}

export interface ModelTurn {
  model: string;
  system: string;
  messages: Message[];
  tools: { name: string; description: string; schema: Json }[];
  effort: string;
  max_tokens: number;
  intent: { cache: "long" | "short" | "none" | null; key: string | null } | null;
  conversation: string;
}

export interface Call {
  url: string;
  headers: [string, string][];
  body: string | null;
}

export type Frame =
  | { kind: "sse"; event: string; data: string }
  | { kind: "binary"; headers: [string, string][]; payload: string }
  | { kind: "json"; value: Json };

export interface TokenUsage {
  input: number | null;
  output: number | null;
  cache_read: number | null;
  cache_write: number | null;
  searches: number | null;
  credits: number | null;
}

export interface Refusal {
  kind: "unauthorized" | "too_long" | "overloaded" | "provider" | "network";
  message: string;
  retry_after_ms: number | null;
}

export type StreamEvent =
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "seal"; payload: string | null; origin: string | null }
  | { type: "break" }
  | { type: "block"; block: Block }
  | { type: "tool_input"; name: string; piece: string }
  | { type: "searching"; id: string; query: string }
  | { type: "searched"; id: string; found: string }
  | { type: "usage"; usage: TokenUsage }
  | { type: "stop"; reason: "end_turn" | "tool_use" | "max_tokens" | "refusal" | "pause_turn" }
  | { type: "served"; model: string }
  | { type: "error"; refusal: Refusal }
  | { type: "done" };

export interface ProviderDefinition {
  metadata?: Metadata;
  info: {
    id: string;
    name: string;
    label: string;
    access: "key" | "browser" | "code";
    rank: number;
    window: number;
    framing: "sse" | "binary" | "ndjson";
  };
  settings: [string, string][];
  routing?: { owns: string[]; serves_all: boolean; aliases: [string, string][] };
  pricing?: Json;
  base(ctx: ProviderContext, config: Config): string;
  headers(ctx: ProviderContext, config: Config): [string, string][];
  encode(ctx: ProviderContext, config: Config, turn: ModelTurn): Promise<{ call: Call; state: unknown }>;
  frame(state: unknown, frame: Frame): StreamEvent[];
  classify(status: number, body: string): Refusal;
  catalog(ctx: ProviderContext, config: Config): Promise<Model[]>;
}

export interface Provider {
  (id: string, options?: { effort?: Effort }): LanguageModel;
  readonly id: string;
  readonly definition: ProviderDefinition;
  readonly credentials: Credentials;
  readonly settings: Record<string, string>;
  metadata: Metadata;
  models(): Promise<Model[]>;
}

export interface Span {
  readonly traceId: string;
  readonly spanId: string;
  set(attributes: Record<string, string | number | boolean>): void;
  event(name: string, attributes?: Record<string, string | number | boolean>): void;
  fail(message: string): void;
  child(name: string, attributes?: Record<string, string | number | boolean>): Span;
  end(): void;
}

export interface Telemetry {
  endpoint: string;
  headers?: Record<string, string>;
  attributes?: Record<string, string>;
}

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

export interface ModelCall {
  part: string;
  model: string;
  at: number;
  took?: number;
  task?: string;
  input?: number;
  output?: number;
  cache_read?: number;
  cache_write?: number;
  credits?: number;
  cost?: number;
}

export interface HookEvents {
  SessionStart: { input: { resumed: boolean }; update: never };
  SessionEnd: { input: Record<string, never>; update: never };
  SystemPrompt: { input: { system: string; agents: Named[]; skills: Named[] }; update: { system: string } };
  UserPromptSubmit: { input: { prompt: { text: string }; message: Message; room: Room }; update: { prompt: Prompt | string } };
  SubagentStart: {
    input: { agent: string; thread: string; task: string; fork: boolean; args: Json; root: string; messages: Message[] };
    update: { prompt: string } | { root: string } | { report: string };
  };
  SubagentStop: { input: { agent: string; thread: string; ok: boolean; stopped: boolean; report: string; messages: Message[] }; update: { report: string } };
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

export type SessionEvent =
  | { type: "turn_start" }
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "tool_call"; id: string; name: string; args: Json; preview?: string | null }
  | { type: "tool_result"; id: string; name: string; ok: boolean; text: string; preview?: string | null }
  | { type: "running"; text: string }
  | { type: "usage"; input: number; output: number; window: number }
  | { type: "note"; text: string }
  | { type: "skill"; skill: string; args: string }
  | { type: "agent_start"; id: string; agent: string; label: string; args: Json }
  | { type: "agent_step"; id: string; label: string; tool: string; step: string; tokens: number }
  | { type: "agent_text"; id: string; text: string }
  | { type: "agent_result"; id: string; ok: boolean; text: string }
  | { type: "agent_done"; id: string; label: string; ok: boolean; text: string }
  | { type: "custom"; name: string; data: Json }
  | { type: "turn_end"; outcome: Outcome }
  | { type: "error"; message: string };

export interface Approval {
  tool: string;
  args: Json;
  preview?: string;
  reason?: string;
  from?: string;
}

export type ApprovalAnswer = "yes" | "no";

export interface Handlers {
  approve?(request: Approval): Promise<ApprovalAnswer>;
}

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

export interface SessionOptions {
  id?: string;
  resume?: { messages: Message[]; calls?: ModelCall[]; folders?: string[]; metadata?: Metadata; startedAt?: number };
  config?: Json;
  root: string;
  agent: Agent;
  hooks?: AnyHook[];
  handlers?: Handlers;
}

export interface Spent {
  part: string;
  calls: number;
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
  took_ms: number;
  credits: number | null;
  cost: number | null;
}

export interface Spend {
  total: Spent;
  byPart: Spent[];
  byModel: Spent[];
}

export interface ContextUsage {
  used: number;
  window: number;
}

export interface Turn extends AsyncIterable<SessionEvent>, PromiseLike<Outcome> {
  cancel(): void;
}

export interface Agents {
  threads(): { id: string; agent: string; state: "running" | "done" | "failed" | "stopped" }[];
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
