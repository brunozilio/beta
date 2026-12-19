import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ASSETS } from "./assets";
import { keep, load } from "./config";
import { Console } from "./console";
import { blank, Flow } from "./flow";
import * as git from "./git";
import * as github from "./github";
import * as jira from "./jira";
import { listening } from "./listen";
import { canPick, checked, looked, pickFolder, Projects, repositoriesOf } from "./projects";
import { Runner } from "./runner";
import { atLeast, eventFor, may, owned, personOf, sees, type Person } from "./people";
import * as tasks from "./tasks";
import { spaces } from "./spaces";
import { Store } from "./store";
import type { Card, Column } from "./types";

const config = load();
const store = new Store(config.data);
const runner = new Runner(store, config.program);
const projects = new Projects(config.data);
const flow = new Flow(config, store, runner, projects);
const console_ = new Console(config);
runner.onMenu = (menu) => {
  console_.menu = menu;
};
runner.onMentions = (mentions) => {
  console_.mentions = mentions;
};

for (const card of store.all()) {
  if (card.project || !card.repo) continue;
  const owner = projects.all().find((project) => repositoriesOf(project).some((repo) => repo.path === card.repo));
  const project = owner ?? projects.put(checked({ name: card.repo.split("/").pop(), folders: [card.repo] }));
  card.project = project.id;
  store.put(card, false);
}
const COLUMNS: Column[] = ["backlog", "planning", "working", "review", "done"];
const EFFORTS = ["low", "medium", "high", "xhigh", "max"];

type Handler = (request: Request, card: Card | undefined, body: any, id: string | undefined, person: Person) => Promise<Response> | Response;

function shown(person: Person) {
  const context = (project: { context: string }) => (atLeast(person, "admin") ? project.context : "");
  return projects.all().map((project) => ({ ...project, context: context(project), repos: repositoriesOf(project) }));
}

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

function chosenModel(value: unknown): string {
  return typeof value === "string" && config.models.includes(value) && value !== config.model ? value : "";
}

const routes: Record<string, Handler> = {
  "GET /api/state": (_request, _card, _body, _id, person) =>
    reply({
      name: config.name,
      cards: store.all().filter((card) => sees(person, card)),
      projects: shown(person),
      workspace: config.workspace,
      model: config.model,
      models: config.models,
      effort: config.effort,
      connections: { ...status, jiraConfigured: Boolean(config.jira), jql: config.jql },
      skills: skills(),
      picker: canPick(),
      menu: console_.menu,
      mentions: console_.mentions,
      console: atLeast(person, "admin") ? console_.card() : null,
    }),
  "POST /api/cards": (_request, _card, body, _id, person) => {
    const title = String(body.title ?? "").trim();
    if (!title) return refuse("write what the task is about");
    const project = body.project ? projects.get(String(body.project)) : undefined;
    if (body.project && !project) return refuse("that project no longer exists; choose another");
    const made = owned(
      person,
      blank({
        title: title.slice(0, 200),
        description: String(body.description ?? ""),
        project: project?.id ?? "",
        model: chosenModel(body.model),
        ...(EFFORTS.includes(body.effort) ? { effort: body.effort } : {}),
      }),
    );
    const card = store.put(made);
    if (body.start) flow.start(card);
    return reply(card);
  },
  "POST /api/console": (_request, _card, body) => {
    const text = String(body.text ?? "").trim();
    if (!text) return refuse("type a command first");
    if (console_.runner.running(console_.card().id) && !console_.runner.alive(console_.card().id)) return refuse("the console is still starting; wait a moment");
    console_.run(text.slice(0, 20000));
    return reply(console_.card());
  },
  "POST /api/console/dialog": (_request, _card, body) => {
    const asked = Number(body.asked);
    if (!Number.isInteger(asked)) return refuse("name the dialog being answered");
    if (!console_.reply(asked, { value: body.value, closed: Boolean(body.closed) })) return refuse("that dialog is no longer open", 409);
    return reply(console_.card());
  },
  "POST /api/console/stop": () => reply({ stopped: console_.runner.interrupt(console_.card().id) }),
  "DELETE /api/console": () => {
    console_.forget();
    return reply(console_.card());
  },
  "POST /api/jira/sync": async () => reply({ added: await flow.sync() }),
  "GET /api/spaces": async (request) => reply(await spaces(config, new URL(request.url).searchParams.has("fresh"))),
  "POST /api/folders/look": (_request, _card, body) => reply({ folders: (Array.isArray(body.paths) ? body.paths : []).slice(0, 30).map(looked) }),
  "POST /api/folders/pick": async () => reply({ path: await pickFolder() }),
  "POST /api/projects": (_request, _card, body) => reply(projects.put(checked(body))),
  "PUT /api/projects/:id": (_request, _card, body, id) => {
    const before = projects.get(id ?? "");
    if (!before) return refuse("no such project", 404);
    return reply(projects.put(checked(body, before)));
  },
  "DELETE /api/projects/:id": (_request, _card, _body, id) => {
    if (!projects.get(id ?? "")) return refuse("no such project", 404);
    const used = store.all().filter((card) => card.project === id && card.column !== "done").length;
    if (used) return refuse(`${used} open ${used === 1 ? "task belongs" : "tasks belong"} to this project; finish or delete them first`);
    projects.remove(id ?? "");
    return reply({ ok: true });
  },
  "PUT /api/jira/query": async (_request, _card, body) => {
    if (typeof body.jql !== "string" || body.jql.length > 2000) return refuse("write the JQL that lists the tasks to import");
    keep(config, body.jql);
    return reply({ jql: config.jql, added: config.jira ? await flow.sync() : 0 });
  },
  "PATCH /api/cards/:id": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    if (typeof body.title === "string" && body.title.trim()) card.title = body.title.trim();
    if (EFFORTS.includes(body.effort)) card.effort = body.effort;
    if (typeof body.model === "string") card.model = chosenModel(body.model);
    return reply(store.put(card));
  },
  "DELETE /api/cards/:id": async (_request, card) => {
    if (!card) return refuse("no such task", 404);
    runner.close(card.id);
    if (card.worktree) await tasks.drop(card);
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
    if (body.choice === "dismiss") {
      flow.dismiss(card);
      return reply(card);
    }
    if (!["accept", "auto", "manual"].includes(body.choice)) return refuse("accept the plan or keep planning");
    flow.accept(card);
    return reply(card);
  },
  "POST /api/cards/:id/message": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    const text = String(body.text ?? "").trim();
    if (!text) return refuse("write a message first");
    if (runner.running(card.id) && !runner.alive(card.id)) return refuse("the agent is still starting; wait a moment");
    const effort = EFFORTS.includes(body.effort) ? body.effort : card.effort;
    if (card.planState === "pending" && !card.items.some((item) => item.kind === "ask" && item.status === "pending")) card.planState = "none";
    flow.say(card, text.slice(0, 20000), effort);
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
  "POST /api/cards/:id/dialog": (_request, card, body) => {
    if (!card) return refuse("no such task", 404);
    const asked = Number(body.asked);
    if (!Number.isInteger(asked)) return refuse("name the dialog being answered");
    if (!runner.dialog(card, asked, { value: body.value, closed: Boolean(body.closed) })) return refuse("that dialog is no longer open", 409);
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
    const diff = await tasks.changes(card);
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
    const listed = await tasks.files(card, card.repo);
    const ranked = listed
      .filter((path) => path.toLowerCase().includes(query))
      .sort((a, b) => {
        const name = (path: string) => (path.split("/").pop() ?? "").toLowerCase().startsWith(query) ? 0 : 1;
        return name(a) - name(b) || a.length - b.length;
      });
    return reply({ files: ranked.slice(0, 8) });
  },
};

function route(method: string, path: string): { handler: Handler; name: string; id?: string; project?: boolean } | null {
  const exact = routes[`${method} ${path}`];
  if (exact) return { handler: exact, name: `${method} ${path}` };
  const project = path.match(/^\/api\/projects\/([0-9a-f-]{36})$/);
  if (project) {
    const name = `${method} /api/projects/:id`;
    const handler = routes[name];
    return handler ? { handler, name, id: project[1], project: true } : null;
  }
  const found = path.match(/^\/api\/cards\/([0-9a-f-]{36})(\/[a-z]+)?$/);
  if (!found) return null;
  const name = `${method} /api/cards/:id${found[2] ?? ""}`;
  const handler = routes[name];
  return handler ? { handler, name, id: found[1] } : null;
}

function events(person: Person): Response {
  let unlisten = () => {};
  let beat: ReturnType<typeof setInterval>;
  const stream = new ReadableStream({
    start(controller) {
      const send = (data: unknown) => {
        const told = eventFor(person, data);
        if (told) controller.enqueue(`data: ${JSON.stringify(told)}\n\n`);
      };
      const unlistenCards = store.listen((card) => send(card));
      const unlistenConsole = console_.listen(send);
      unlisten = () => {
        unlistenCards();
        unlistenConsole();
      };
      controller.enqueue(": open\n\n");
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

function serve() {
  try {
    return listening({ port: config.port, chosen: Boolean(process.env.BOARD_PORT) }, (port) => Bun.serve({
      hostname: config.host,
      port,
      idleTimeout: 0,
      async fetch(request) {
        const url = new URL(request.url);
        const host = (request.headers.get("host") || "").replace(/:\d+$/, "");
        if (!["127.0.0.1", "localhost", config.host].includes(host)) return new Response("unknown host", { status: 421 });
        const person = personOf(request.headers);
        if (url.pathname === "/api/events") return events(person);
        if (url.pathname.startsWith("/api/")) {
          if (request.method !== "GET" && !local(request)) return refuse("requests come only from this board", 403);
          const found = route(request.method, url.pathname);
          if (!found) return refuse("no such route", 404);
          if (!may(person, found.name)) return refuse("your role on this server does not allow that; ask whoever manages it", 403);
          const held = found.id && !found.project ? store.get(found.id) : undefined;
          const card = held && sees(person, held) ? held : undefined;
          if (card && request.method !== "GET" && atLeast(person, "operator")) owned(person, card);
          const body = request.method === "GET" || request.method === "DELETE" ? {} : await request.json().catch(() => ({}));
          try {
            return await found.handler(request, card, body, found.id, person);
          } catch (error) {
            return refuse(error instanceof Error ? error.message : String(error), 500);
          }
        }
        const file = Object.hasOwn(ASSETS, url.pathname) ? ASSETS[url.pathname] : ASSETS["/index.html"];
        return new Response(Bun.file(file), { headers: { "Cache-Control": "no-store" } });
      },
    }));
  } catch (error) {
    const why = error instanceof Error ? error.message : String(error);
    console.error(`the board cannot listen on ${config.host}:${config.port}: ${why}; stop what uses that port or set BOARD_PORT`);
    process.exit(1);
  }
}

const server = serve();

connections();
console_.start();
setInterval(() => flow.refresh().catch(() => {}), 60000);
console.log(`board on http://${server.hostname}:${server.port} · workspace ${config.workspace}`);
