import { answered, hookContext, timed, toolContext, type Seated } from "./context";
import { replacing, type Declared } from "./declare";
import { EngineError } from "./errors";
import type { Asked, Peer } from "./peer";
import { credentials } from "./providers";
import { tally } from "./spend";
import { Turn } from "./turn";
import type {
  Agent,
  AnyHook,
  Approval,
  Assignment,
  ContextUsage,
  Handlers,
  HookResult,
  Json,
  Message,
  Metadata,
  Model,
  ModelCall,
  Prompt,
  Provider,
  Session as SessionApi,
  SessionEvent,
  Signal,
  Skill,
  Spend,
} from "./types";

type Fields = { [key: string]: Json };

const TIMEOUT = 30_000;

function fields(value: Json): Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}

export class Session implements SessionApi, Seated {
  metadata: Metadata;
  readonly startedAt: number;
  main: Agent;
  declared!: Declared;
  private kept: Message[];
  private added: string[];
  private calls: ModelCall[];
  private loaded: string[] = [];
  private armed: string[] = [];
  private listeners = new Set<(event: SessionEvent) => void>();
  private turn: Turn | null = null;
  private aborting = new AbortController();
  private last: ContextUsage = { used: 0, window: 0 };
  private running = new Map<string, { id: string; agent: string; state: "running" | "done" | "failed" | "stopped" }>();

  constructor(
    readonly id: string,
    private peer: Peer,
    private handlers: Handlers,
    main: Agent,
    resume: { messages: Message[]; calls?: ModelCall[]; folders?: string[]; metadata?: Metadata; startedAt?: number } | undefined,
    now: number,
  ) {
    this.main = main;
    this.metadata = resume?.metadata ?? {};
    this.startedAt = resume?.startedAt ?? now;
    this.kept = [...(resume?.messages ?? [])];
    this.added = [...(resume?.folders ?? [])];
    this.calls = [...(resume?.calls ?? [])];
  }

  get signal(): Signal {
    return this.aborting.signal;
  }

  private subagent(agent: Agent): void {
    if (this.declared.agents.get(agent.name) !== agent || agent === this.main) {
      throw new EngineError(`the agent ${agent.name} is no subagent of this session; give it to the main agent's subagents`);
    }
  }

  readonly agents = {
    run: async (agent: Agent, prompt: string, label?: string) => {
      this.subagent(agent);
      const done = fields(await this.ask("session.run_agent", { agent: agent.name, prompt, label: label ?? agent.name }));
      return { thread: String(done.thread ?? ""), report: String(done.report ?? "") };
    },
    continue: async (thread: string, message: string) => String(await this.ask("session.continue_agent", { thread, message })),
    stop: (thread: string) => {
      this.peer.notify("session.stop_agent", { session: this.id, thread });
      const found = this.running.get(thread);
      if (found !== undefined && found.state === "running") found.state = "stopped";
    },
    tell: (thread: string, text: string) => this.peer.notify("session.tell_agent", { session: this.id, thread, text }),
    threads: () => [...this.running.values()],
    skill: async (skill: Skill) => {
      await this.ask("session.skill", { skill: skill.name });
      this.armed = [skill.name];
    },
  };

  async assign(assignment: Assignment): Promise<string> {
    this.subagent(assignment.agent);
    await this.ask("session.metadata", { metadata: this.metadata });
    const { thread, agent, prompt, label, history, root, model, effort } = assignment;
    const given = { thread, agent: agent.name, prompt, label: label ?? agent.name, history: (history ?? []) as unknown as Json };
    return String(await this.ask("session.assign", { ...given, root: root ?? null, model: model ?? null, effort: effort ?? null }));
  }

  async setAgent(agent: Agent): Promise<void> {
    await this.ask("session.set_agent", { agent: replacing(this.declared, agent) });
    this.main = agent;
  }

  async setTask(task: string | null): Promise<void> {
    await this.ask("session.set_task", { task });
  }

  own(): AnyHook[] {
    const kept = (messages: Message[]) => {
      this.kept = messages;
    };
    return [
      { name: "sdk.appended", event: "MessagesAppended", metadata: {}, run: (_ctx, input) => kept([...this.kept, ...input.messages]) },
      { name: "sdk.rewritten", event: "ConversationRewritten", metadata: {}, run: (_ctx, input) => kept([...input.messages]) },
      { name: "sdk.called", event: "PostModelCall", metadata: {}, run: (_ctx, input) => void this.calls.push(input.call) },
    ];
  }

  agent(thread: string): Agent {
    if (thread === "main") return this.main;
    const name = thread.replace(/-\d+$/, "");
    return this.declared.agents.get(name) ?? this.main;
  }

  messages(): Message[] {
    return [...this.kept];
  }

  skills(): string[] {
    return [...this.loaded];
  }

  send(prompt: string | Prompt): Turn {
    const given: Prompt = typeof prompt === "string" ? { text: prompt } : prompt;
    return this.begin("session.send", { prompt: { text: given.text, images: given.images ?? [], extra: given.extra ?? null } as unknown as Json });
  }

  wake(text: string): Turn {
    return this.begin("session.wake", { text });
  }

  async compact(focus?: string): Promise<boolean> {
    await this.ask("session.metadata", { metadata: this.metadata });
    return (await this.ask("session.compact", { focus: focus ?? null })) === true;
  }

  async waiting(): Promise<boolean> {
    await this.ask("session.metadata", { metadata: this.metadata });
    return (await this.ask("session.waiting", {})) === true;
  }

  cancel(): void {
    this.aborting.abort();
    this.peer.notify("session.cancel", { session: this.id });
  }

  addFolder(folder: string): boolean {
    if (this.added.includes(folder)) return false;
    this.added.push(folder);
    void this.ask("session.add_folder", { folder }).catch((error) => this.publish({ type: "error", message: String(error) }));
    return true;
  }

  folders(): string[] {
    return [...this.added];
  }

  async relist(provider: string): Promise<Model[]> {
    return this.provider(provider).models();
  }

  private provider(id: string): Provider {
    const found = this.declared.providers.find((each) => each.id === id);
    if (found === undefined) throw new EngineError(`this session has no provider ${id}; give it to an agent's model`);
    return found;
  }

  async fire(event: string, input: Json): Promise<HookResult> {
    await this.ask("session.metadata", { metadata: this.metadata });
    return (await this.ask("session.fire", { event, input })) as unknown as HookResult;
  }

  spend(): Spend {
    return tally(this.calls);
  }

  context(): ContextUsage {
    return { ...this.last };
  }

  on(listener: (event: SessionEvent) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  async close(): Promise<void> {
    await this.ask("session.close", {});
  }

  record(span: Json): void {
    this.peer.notify("telemetry.span", { session: this.id, span });
  }

  publish(event: SessionEvent): void {
    this.watch(event);
    this.turn?.push(event);
    for (const listener of this.listeners) listener(event);
  }

  async handle(asked: Asked): Promise<Json> {
    const params = fields(asked.params);
    switch (asked.method) {
      case "hook.run":
        return this.hook(asked, params);
      case "tool.run":
      case "tool.preview":
        return this.tool(asked, params);
      case "approve":
        return this.approve(params);
      case "credentials.get":
      case "credentials.put":
        return credentials(this.provider(String(params.provider)), asked.method, asked.params);
      default:
        throw new EngineError(`the channel answers no ${asked.method}`);
    }
  }

  private begin(method: string, params: Fields): Turn {
    this.aborting = new AbortController();
    this.loaded = this.armed;
    this.armed = [];
    const answer = this.ask("session.metadata", { metadata: this.metadata }).then(() => this.ask(method, params));
    const turn = new Turn(answer, () => this.cancel());
    this.turn = turn;
    void turn.then(
      () => this.ended(turn),
      () => this.ended(turn),
    );
    return turn;
  }

  private ended(turn: Turn): void {
    if (this.turn === turn) this.turn = null;
  }

  private ask(method: string, params: Fields): Promise<Json> {
    return this.peer.request(method, { session: this.id, ...params });
  }

  private watch(event: SessionEvent): void {
    if (event.type === "usage") this.last = { used: event.input, window: event.window };
    if (event.type === "skill") this.loaded.push(event.skill);
    if (event.type === "agent_start") this.running.set(event.id, { id: event.id, agent: event.agent, state: "running" });
    if (event.type === "agent_done") {
      const found = this.running.get(event.id);
      if (found !== undefined && found.state !== "stopped") found.state = event.ok ? "done" : "failed";
    }
  }

  private async hook(asked: Asked, params: Fields): Promise<Json> {
    const hook = this.declared.hooks.get(String(params.hook));
    if (hook === undefined) throw new EngineError(`the channel declared no hook ${String(params.hook)}`);
    const ctx = hookContext(this, this.peer, params.ctx ?? null, asked.id, hook);
    const run = hook.run as (ctx: unknown, input: unknown) => HookResult | void | Promise<HookResult | void>;
    const result = await timed(Promise.resolve(run(ctx, params.input ?? null)), hook.timeout ?? TIMEOUT, hook.name);
    return answered(result, this.metadata);
  }

  private async tool(asked: Asked, params: Fields): Promise<Json> {
    const tool = this.declared.tools.get(String(params.tool));
    if (tool === undefined) throw new EngineError(`the channel declared no tool ${String(params.tool)}`);
    const ctx = toolContext(this, this.peer, params.ctx ?? null, asked.id, tool);
    const args = (params.args ?? null) as never;
    if (asked.method === "tool.preview") return (await tool.preview?.(ctx, args)) ?? null;
    const output = await tool.run(ctx, args);
    if (typeof output === "string") return { text: output, images: [], metadata: this.metadata };
    return { text: output.text, images: (output.images ?? []) as unknown as Json, metadata: this.metadata };
  }

  private async approve(params: Fields): Promise<Json> {
    const approve = this.handlers.approve;
    if (approve === undefined) return "no";
    const optional = (value: Json | undefined) => (typeof value === "string" ? value : undefined);
    const request: Approval = {
      tool: String(params.tool),
      args: params.args ?? null,
      preview: optional(params.preview),
      reason: optional(params.reason),
      from: optional(params.from),
    };
    return (await approve(request)) === "yes" ? "yes" : "no";
  }
}
