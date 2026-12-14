import type { Json, Ports, Message, Metadata, ProviderDefinition, Credentials } from "./index";
import {
  createEngine, createProvider, defineTool, defineAgent, defineSkill, defineHook,
} from "./index";

declare const ports: Ports;
declare const openaiApi: ProviderDefinition;
declare const anthropicApi: ProviderDefinition;
declare function keyFrom(name: string): Credentials;
declare function runInSandbox(command: string, folder: string): Promise<{ status: number; output: string }>;
declare function readFromBucket(path: string): Promise<string>;
declare const db: {
  insert(table: string, row: Record<string, unknown>): Promise<void>;
  update(table: string, id: string, fields: Record<string, unknown>): Promise<void>;
  remove(table: string, where: Record<string, unknown>): Promise<void>;
  get(table: string, id: string): Promise<Record<string, unknown> | null>;
  list(table: string, where: Record<string, unknown>): Promise<Record<string, unknown>[]>;
};

declare module "./hooks" {
  interface HookEvents {
    SessionNameSet: { input: { title: string }; update: never };
    ModeChange: { input: { from: string; to: string }; update: never };
  }
}
declare const process: { stdout: { write(text: string): void } };
declare const console: { log(...values: unknown[]): void };

const openai = createProvider(openaiApi, { credentials: keyFrom("OPENAI_API_KEY") });
const anthropic = createProvider(anthropicApi, { credentials: keyFrom("ANTHROPIC_API_KEY") });

const gpt5 = openai("gpt-5", { effort: "high" });
const mini = openai("gpt-5-mini", { effort: "low" });
const opus = anthropic("claude-opus", { effort: "high" });

const command = (args: Json) => String((args as { command?: string }).command ?? "");

const bash = defineTool<{ command: string }>({
  name: "Bash",
  description: "Runs a command in the project's sandbox.",
  schema: { type: "object", properties: { command: { type: "string" } }, required: ["command"] },
  async run(ctx, args) {
    const ran = await runInSandbox(args.command, ctx.root);
    if (ran.status !== 0) throw new Error(`exit ${ran.status}\n${ran.output}`);
    return ran.output;
  },
});

const read = defineTool<{ file_path: string }>({
  name: "Read",
  description: "Reads a file of the project.",
  schema: { type: "object", properties: { file_path: { type: "string" } }, required: ["file_path"] },
  async run(ctx, args) {
    const fetching = ctx.span.child("bucket.read", { "bucket.path": args.file_path });
    try {
      const text = await readFromBucket(args.file_path);
      fetching.set({ "bucket.bytes": text.length });
      return text;
    } catch (error) {
      fetching.fail(String(error));
      throw error;
    } finally {
      fetching.end();
    }
  },
});

const review = defineSkill({
  name: "review",
  description: "Reviews the current diff.",
  instructions: "Run git diff, read each changed file, report problems by severity.",
});

const reads = (tool: string, args: Json) =>
  tool === "Read" || (tool === "Bash" && /^(ls|cat|git (status|log|diff))\b/.test(command(args)));

const touched = (tool: string, args: Json, root: string): string[] => {
  const given = args as { file_path?: string; command?: string };
  if (tool === "Read") return [given.file_path ?? ""];
  if (tool === "Bash") return [root, ...command(args).split(/\s+/).filter((word) => word.includes("/") || word.startsWith("."))];
  return [];
};

const secrets = defineHook({
  name: "secrets",
  event: "PreToolUse",
  run: (_ctx, { attempt }) =>
    touched(attempt.tool, attempt.args, attempt.root).some((path) => /(^|\/)\.env(\.|$)|\.pem$|\/\.ssh\//.test(path))
      ? { block: "that file holds secrets; ask the person for the value you need" }
      : undefined,
});

const reviewReadsDiff = defineHook({
  name: "review-reads-diff",
  event: "PreToolUse",
  tools: ["Bash"],
  run: (ctx, { attempt }) =>
    ctx.skills().includes("review") && command(attempt.args).startsWith("git diff") ? { allow: true as const } : undefined,
});

const parallelReads = defineHook({
  name: "parallel-reads",
  event: "PreToolBatch",
  run: (_ctx, { calls }) => {
    const reading = calls.every((call) => reads(call.tool, call.args));
    return reading ? { update: { groups: [calls.map((_, index) => index)] } } : undefined;
  },
});

const migrations = defineHook({
  name: "migrations",
  event: "PreToolUse",
  tools: ["Bash"],
  run: (_ctx, { attempt }) => (command(attempt.args).includes("migrate") ? { confirm: "this runs a database migration" } : undefined),
});

const meter = defineHook({
  name: "meter",
  event: "StepEnd",
  agents: "main",
  metadata: { warnedAt: 0 },
  run: (ctx, r) => {
    const line = `[meter] turn ${r.turn} | context ${r.context} / ${r.window ?? "?"} | $${(r.cost ?? 0).toFixed(2)}`;
    const cost = r.cost ?? 0;
    const warnedAt = Number(ctx.self.metadata.warnedAt);
    if (cost - warnedAt < 1) return { context: line };
    ctx.self.metadata.warnedAt = Math.floor(cost);
    ctx.session.metadata.spentWarnings = Number(ctx.session.metadata.spentWarnings ?? 0) + 1;
    return { context: line, show: `this session passed $${Math.floor(cost)}` };
  },
});

const title = defineHook({
  name: "title",
  event: "TurnEnd",
  agents: "main",
  async run(ctx, { outcome }) {
    if (outcome.ended !== "done" || ctx.session.metadata.title !== undefined) return;
    const said = ctx.messages().flatMap((m) => m.blocks.flatMap((b) => (b.type === "text" ? [`${m.role}: ${b.text}`] : [])));
    const named = await ctx.llm({
      label: "title",
      model: mini,
      system: "Name this conversation in six words at most. Answer only the name, no quotes.",
      messages: [{ role: "user", blocks: [{ type: "text", text: said.join("\n").slice(0, 4000) }] }],
    });
    const title = named.trim().slice(0, 80);
    ctx.session.metadata.title = title;
    await ctx.fire("SessionNameSet", { title });
    return { show: `named: ${title}` };
  },
});

const compaction = defineHook({
  name: "compaction",
  event: "ContextFull",
  async run(ctx) {
    const all = ctx.messages();
    const summary = await ctx.llm({
      label: "compact",
      prefix: "main",
      messages: [...all.slice(0, -6), { role: "user", blocks: [{ type: "text", text: "Summarize the work so far." }] }],
    });
    const summarized: Message = { role: "user", blocks: [{ type: "text", text: summary }] };
    return { messages: { from: 0, to: all.length - 6, with: [summarized] }, show: "conversation compacted" };
  },
});

const createRow = defineHook({
  name: "create-row",
  event: "SessionStart",
  run: async (ctx, { resumed }) => {
    if (!resumed) await db.insert("sessions", { id: ctx.session.id, root: ctx.root, started_at: Date.now() });
  },
});

const saveName = defineHook({
  name: "save-name",
  event: "SessionNameSet",
  run: (ctx, { title }) => db.update("sessions", ctx.session.id, { title }),
});

const savePrompt = defineHook({
  name: "save-prompt",
  event: "UserPromptSubmit",
  agents: "main",
  run: (ctx, { message }) => db.insert("messages", { session: ctx.session.id, message }),
});

const saveReply = defineHook({
  name: "save-reply",
  event: "PostModelCall",
  agents: "main",
  run: async (ctx, { reply, call }) => {
    await db.insert("messages", { session: ctx.session.id, message: reply });
    await db.insert("calls", { session: ctx.session.id, call });
  },
});

const saveResult = defineHook({
  name: "save-result",
  event: "PostToolUse",
  agents: "main",
  run: (ctx, { result }) => db.insert("messages", { session: ctx.session.id, message: { role: "user", blocks: [result] } }),
});

const saveRewrite = defineHook({
  name: "save-rewrite",
  event: "ConversationRewritten",
  run: async (ctx, { messages }) => {
    await db.remove("messages", { session: ctx.session.id });
    for (const message of messages) await db.insert("messages", { session: ctx.session.id, message });
  },
});

const closeRow = defineHook({
  name: "close-row",
  event: "SessionEnd",
  run: (ctx) => db.update("sessions", ctx.session.id, { ended_at: Date.now(), metadata: ctx.session.metadata }),
});

async function resumed(id: string) {
  const row = await db.get("sessions", id);
  if (row === null) return undefined;
  const messages = (await db.list("messages", { session: id })).map((each) => each.message as Message);
  return {
    messages,
    metadata: (row.metadata ?? {}) as Metadata,
    startedAt: Number(row.started_at),
  };
}

const verify = defineHook({
  name: "verify",
  event: "Stop",
  agents: "main",
  run: (ctx) => {
    const edited = ctx.messages().some((m) => m.blocks.some((b) => b.type === "tool_use" && (b.name === "Edit" || b.name === "Write")));
    return edited ? { block: "you changed files; run the tests before you answer" } : undefined;
  },
});

const limit = defineHook({
  name: "limit",
  event: "PreModelCall",
  run: (_ctx, { calls }) => (calls >= 100 ? { block: "100 model calls in one message; say how to go on" } : undefined),
});

const explore = defineAgent({
  name: "explore",
  description: "Finds code and answers where things are.",
  instructions: "Search, read, report paths and lines. Change nothing.",
  model: mini,
  tools: [read, bash],
});

const reviewer = defineAgent({
  name: "reviewer",
  description: "Reviews a diff with another model than the author's.",
  instructions: "Read the diff and the files around it; report problems by severity.",
  model: opus,
  tools: [read, bash],
  skills: [review],
});

const main = defineAgent({
  name: "main",
  description: "The agent the person talks to.",
  instructions: "You help with this project. Read before you change; run the tests after.",
  model: gpt5,
  tools: [read, bash],
  skills: [review],
  subagents: [explore, reviewer],
  hooks: [meter, limit, verify],
});

const mode = (ctx: { session: { metadata: Metadata } }) => String(ctx.session.metadata.mode ?? "default");

const permissions = defineHook({
  name: "permissions",
  event: "PreToolUse",
  run: (ctx, { attempt }) => {
    const reading = reads(attempt.tool, attempt.args);
    if (mode(ctx) === "bypass" || reading) return { allow: true as const };
    if (mode(ctx) === "plan") return { block: "plan mode: present the plan first" };
    return undefined;
  },
});

const planInstructions = defineHook({
  name: "plan-instructions",
  event: "ModeChange",
  run: (_ctx, { to }) => (to === "plan" ? { context: "Plan mode: read and plan; change nothing until the plan is approved." } : undefined),
});

const terse = defineHook({
  name: "terse",
  event: "SystemPrompt",
  run: (ctx, { system }) => (ctx.agent.thread === "main" ? { update: { system: `${system}\n\nLead with the result.` } } : undefined),
});

export async function run() {
  const engine = await createEngine({ ports, telemetry: { endpoint: "https://otel.example.com", content: false } });
  const startup = engine.span("channel.startup", { "channel.name": "example" });
  startup.end();

  const id = "2026-12-13-checkout";
  const session = await engine.session({
    id,
    resume: await resumed(id),
    root: "/work/shop",
    agent: main,
    hooks: [terse, permissions, planInstructions, secrets, migrations, reviewReadsDiff, parallelReads, title, compaction, createRow, saveName, savePrompt, saveReply, saveResult, saveRewrite, closeRow],
    handlers: {
      approve: async (request) => (request.reason ? "no" : "yes"),
    },
  });

  session.metadata.ticket = "SHOP-42";
  const found = await session.agents.run(explore, "where is the checkout total computed?");
  console.log(found.report);

  for await (const event of session.send("fix the rounding of the checkout total")) {
    if (event.type === "text") process.stdout.write(event.text);
    if (event.type === "tool_call") console.log(`\n→ ${event.name}`);
  }

  await session.agents.run(reviewer, "review the change in git diff");
  const from = String(session.metadata.mode ?? "default");
  session.metadata.mode = "plan";
  await session.fire("ModeChange", { from, to: "plan" });
  session.setAgent({ ...main, model: opus });
  console.log(session.spend().total);
  await engine.close();
}
