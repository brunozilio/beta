import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, normalize, resolve } from "node:path";
import { keep, load } from "./config";
import { blank, Flow } from "./flow";
import * as git from "./git";
import * as github from "./github";
import * as jira from "./jira";
import { Runner } from "./runner";
import { Store } from "./store";
import type { Card, Column, Mode } from "./types";

const config = load();
const store = new Store(config.data);
const runner = new Runner(store, config.program);
const flow = new Flow(config, store, runner);
const PUBLIC = resolve(import.meta.dir, "../public");
const COLUMNS: Column[] = ["backlog", "planning", "working", "review", "done"];
const MODES: Mode[] = ["default", "accept_edits", "plan", "bypass"];
const EFFORTS = ["low", "medium", "high", "xhigh", "max"];

type Handler = (request: Request, card: Card | undefined, body: any) => Promise<Response> | Response;

function reply(data: unknown, status = 200): Response {
  return Response.json(data, { status });
}

function refuse(message: string, status = 400): Response {
  return reply({ error: message }, status);
}

function skills(): { name: string; description: string }[] {
  if (!existsSync(config.skills)) return [];
  return readdirSync(config.skills)
    .filter((name) => existsSync(join(config.skills, name, "SKILL.md")))
    .map((name) => {
      const text = readFileSync(join(config.skills, name, "SKILL.md"), "utf8");
      const found = text.match(/^description:\s*(.+)$/m);
      return { name, description: (found?.[1] ?? "").replace(/^["']|["']$/g, "").slice(0, 140) };
    });
}

let status = { jira: "", github: "" };
async function connections() {
  const [person, login] = await Promise.all([
    config.jira ? jira.me(config.jira).catch((error) => `error: ${error.message}`) : Promise.resolve(""),
    github.account(),
  ]);
  status = { jira: person, github: login };
}

const routes: Record<string, Handler> = {
  "GET /api/state": () =>
    reply({
      cards: store.all(),
      repos: git.repositories(config.workspace),
      workspace: config.workspace,
      model: config.model,
      effort: config.effort,
      connections: { ...status, jiraConfigured: Boolean(config.jira), jql: config.jql },
      skills: skills(),
    }),
  "POST /api/cards": (_request, _card, body) => {
    const title = String(body.title ?? "").trim();
    if (!title) return refuse("write what the task is about");
    const repo = String(body.repo ?? "");
    const card = store.put(blank({ title: title.slice(0, 200), description: String(body.description ?? ""), repo }));
    if (body.start) flow.start(card);
    return reply(card);
  },
  "POST /api/jira/sync": async () => reply({ added: await flow.sync() }),
  "PUT /api/jira/query": async (_request, _card, body) => {
    if (typeof body.jql !== "string" || body.jql.length > 2000) return refuse("write the JQL that lists the tasks to import");
    keep(config, body.jql);
    return reply({ jql: config.jql, added: config.jira ? await flow.sync() : 0 });
  },
  "PATCH /api/cards/:id": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    if (typeof body.repo === "string" && !card.worktree) card.repo = body.repo;
    if (typeof body.title === "string" && body.title.trim()) card.title = body.title.trim();
    if (EFFORTS.includes(body.effort)) card.effort = body.effort;
    if (MODES.includes(body.mode)) card.mode = body.mode;
    return reply(store.put(card));
  },
  "DELETE /api/cards/:id": async (_request, card) => {
    if (!card) return refuse("no such task", 404);
    runner.close(card.id);
    if (card.worktree) await git.drop(card.repo, card.worktree);
    store.remove(card.id);
    return reply({ ok: true });
  },
  "POST /api/cards/:id/start": (_request, card) => {
    if (!card) return refuse("no such task", 404);
    if (runner.running(card.id)) return refuse("this task is already running");
    flow.start(card);
    return reply(card);
  },
  "POST /api/cards/:id/plan": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    if (body.choice === "keep") {
      const comments = Array.isArray(body.comments) ? body.comments : [];
      flow.change(card, String(body.feedback || (comments.length ? "" : "Keep planning: look again and improve the plan.")).slice(0, 20000), comments);
      return reply(card);
    }
    if (body.choice !== "auto" && body.choice !== "manual") return refuse("choose auto, manual or keep");
    flow.accept(card, body.choice);
    return reply(card);
  },
  "POST /api/cards/:id/message": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    const text = String(body.text ?? "").trim();
    if (!text) return refuse("write a message first");
    if (runner.running(card.id) && !runner.alive(card.id)) return refuse("the agent is still starting; wait a moment");
    const mode: Mode = MODES.includes(body.mode) ? body.mode : card.mode;
    const effort = EFFORTS.includes(body.effort) ? body.effort : card.effort;
    if (card.planState === "pending" && !card.items.some((item) => item.kind === "ask" && item.status === "pending")) card.planState = "none";
    flow.say(card, text.slice(0, 20000), mode, effort);
    return reply(card);
  },
  "POST /api/cards/:id/stop": (_request, card) => {
    if (!card) return refuse("no such task", 404);
    return reply({ stopped: flow.stop(card) });
  },
  "POST /api/cards/:id/answer": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    const asked = Number(body.asked);
    if (!Number.isInteger(asked)) return refuse("name the question being answered");
    flow.answer(card, asked, body);
    return reply(card);
  },
  "POST /api/cards/:id/move": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    if (!COLUMNS.includes(body.column)) return refuse("unknown column");
    flow.move(card, body.column);
    return reply(card);
  },
  "POST /api/cards/:id/deliver": async (_request, card) => {
    if (!card) return refuse("no such task", 404);
    const last = [...card.items].reverse().find((item) => item.kind === "result");
    await flow.deliver(card, last && last.kind === "result" ? last.text : card.title);
    return reply(card);
  },
  "GET /api/cards/:id/rewind": async (request, card) => {
    if (!card) return refuse("no such task", 404);
    const item = new URL(request.url).searchParams.get("item") ?? "";
    return reply({ files: await flow.rewinding(card, item) });
  },
  "POST /api/cards/:id/rewind": async (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    await flow.rewind(card, String(body?.item ?? ""));
    return reply(card);
  },
  "GET /api/cards/:id/diff": async (_request, card) => {
    if (!card) return refuse("no such task", 404);
    if (!card.worktree) return reply({ diff: "" });
    const diff = await git.changes(card.worktree, card.base);
    const counted = git.counted(diff);
    if (counted.added !== card.added || counted.removed !== card.removed) {
      Object.assign(card, counted);
      store.put(card, false);
    }
    return reply({ diff });
  },
  "GET /api/cards/:id/files": async (request, card) => {
    if (!card) return refuse("no such task", 404);
    const query = new URL(request.url).searchParams.get("q")?.toLowerCase() ?? "";
    const listed = await git.files(card.worktree || card.repo);
    const ranked = listed
      .filter((path) => path.toLowerCase().includes(query))
      .sort((a, b) => {
        const name = (path: string) => (path.split("/").pop() ?? "").toLowerCase().startsWith(query) ? 0 : 1;
        return name(a) - name(b) || a.length - b.length;
      });
    return reply({ files: ranked.slice(0, 8) });
  },
};

function route(method: string, path: string): { handler: Handler; id?: string } | null {
  const exact = routes[`${method} ${path}`];
  if (exact) return { handler: exact };
  const found = path.match(/^\/api\/cards\/([0-9a-f-]{36})(\/[a-z]+)?$/);
  if (!found) return null;
  const handler = routes[`${method} /api/cards/:id${found[2] ?? ""}`];
  return handler ? { handler, id: found[1] } : null;
}

function events(): Response {
  let unlisten = () => {};
  let beat: ReturnType<typeof setInterval>;
  const stream = new ReadableStream({
    start(controller) {
      const send = (data: unknown) => controller.enqueue(`data: ${JSON.stringify(data)}\n\n`);
      unlisten = store.listen((card) => send(card));
      beat = setInterval(() => controller.enqueue(": beat\n\n"), 20000);
    },
    cancel() {
      unlisten();
      clearInterval(beat);
    },
  });
  return new Response(stream, { headers: { "Content-Type": "text/event-stream", "Cache-Control": "no-store" } });
}

function local(request: Request): boolean {
  const origin = request.headers.get("origin");
  if (!origin) return true;
  const host = new URL(origin).hostname;
  return host === "127.0.0.1" || host === "localhost" || host === config.host;
}

const server = Bun.serve({
  hostname: config.host,
  port: config.port,
  idleTimeout: 0,
  async fetch(request) {
    const url = new URL(request.url);
    const host = (request.headers.get("host") || "").replace(/:\d+$/, "");
    if (!["127.0.0.1", "localhost", config.host].includes(host)) return new Response("unknown host", { status: 421 });
    if (url.pathname === "/api/events") return events();
    if (url.pathname.startsWith("/api/")) {
      if (request.method !== "GET" && !local(request)) return refuse("requests come only from this board", 403);
      const found = route(request.method, url.pathname);
      if (!found) return refuse("no such route", 404);
      const body = request.method === "GET" || request.method === "DELETE" ? {} : await request.json().catch(() => ({}));
      try {
        return await found.handler(request, found.id ? store.get(found.id) : undefined, body);
      } catch (error) {
        return refuse(error instanceof Error ? error.message : String(error), 500);
      }
    }
    const wanted = normalize(url.pathname === "/" ? "/index.html" : url.pathname);
    const file = join(PUBLIC, wanted);
    if (!file.startsWith(PUBLIC) || !existsSync(file)) return new Response(Bun.file(join(PUBLIC, "index.html")), { headers: { "Cache-Control": "no-store" } });
    return new Response(Bun.file(file), { headers: { "Cache-Control": "no-store" } });
  },
});

connections();
setInterval(() => flow.refresh().catch(() => {}), 60000);
console.log(`board on http://${server.hostname}:${server.port} · workspace ${config.workspace}`);
