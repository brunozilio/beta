import { spawn, type ChildProcess } from "node:child_process";
import { NAME, VARIABLE, VERSION } from "./brand";
import { binary } from "./binary";
import { declare } from "./declare";
import { EngineError, PROTOCOL } from "./errors";
import { createEngine as createRuns } from "./flow/engine";
import type { Engine as Runs, Worker, WorkerOptions } from "./flow/types";
import { Peer, type Asked } from "./peer";
import { ports as standard } from "./ports";
import { Providers } from "./providers";
import { Session } from "./session";
import { quiet, root } from "./span";
import type { Engine as EngineApi, EngineOptions, Json, Ports, SessionEvent, SessionOptions, Span, Welcome } from "./types";

type Fields = { [key: string]: Json };

function fields(value: Json): Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}

class Engine implements EngineApi {
  welcome!: Welcome;
  readonly peer: Peer;
  private sessions = new Map<string, Session>();
  private providers: Providers;
  private runs: Runs[] = [];

  constructor(
    private child: ChildProcess,
    private ports: Ports,
    private options: EngineOptions,
  ) {
    this.providers = new Providers(ports);
    this.peer = new Peer({
      write: (line) => void child.stdin.write(line),
      handle: (asked) => this.handle(asked),
      notified: (method, params) => this.notified(method, params),
    });
    child.stdout.on("data", (chunk) => this.peer.receive(chunk));
    child.on("exit", (code) => this.peer.close(`the engine stopped (exit ${String(code)}); create the engine again`));
    child.on("error", (error) => this.peer.close(`the engine could not start: ${error.message}`));
    child.stdin.on("error", () => undefined);
  }

  span(name: string, attributes?: Record<string, string | number | boolean>): Span {
    if (this.options.telemetry === undefined) return quiet();
    return root((span) => this.peer.notify("telemetry.span", { span }), name, attributes);
  }

  async session(options: SessionOptions): Promise<Session> {
    const id = options.id ?? `${String(this.ports.clock.nowMs()).padStart(13, "0")}-${this.ports.random.token(6)}`;
    if (this.sessions.has(id)) throw new EngineError(`the session ${id} is already open here`);
    const handlers = options.handlers ?? {};
    const session = new Session(id, this.peer, handlers, options.agent, options.resume, this.ports.clock.nowMs());
    session.declared = declare(options, session.own(), id, handlers.approve !== undefined);
    session.declared.providers.forEach((provider) => this.providers.add(provider));
    this.sessions.set(id, session);
    try {
      await this.peer.request("session.open", session.declared.params);
    } catch (error) {
      this.sessions.delete(id);
      throw error;
    }
    const closing = session.close.bind(session);
    session.close = async () => {
      await closing();
      this.sessions.delete(id);
    };
    return session;
  }

  async worker(options: WorkerOptions): Promise<Worker> {
    const { binary, home, env } = this.options;
    const runs = await createRuns({ binary, home, env });
    this.runs.push(runs);
    try {
      return await runs.worker(options);
    } catch (error) {
      this.runs = this.runs.filter((each) => each !== runs);
      await runs.close();
      throw error;
    }
  }

  async close(): Promise<void> {
    for (const runs of this.runs.splice(0)) await runs.close().catch(() => undefined);
    const open = [...this.sessions.values()];
    for (const session of open) session.cancel();
    for (const session of open) await session.close().catch(() => undefined);
    await this.peer.answeredAll();
    this.child.stdin.end();
  }

  private handle(asked: Asked): Promise<Json> {
    const params = fields(asked.params);
    if (params.provider !== undefined && params.call !== undefined) return this.providers.call(asked.method, asked.params);
    const session = this.sessions.get(String(params.session));
    if (session === undefined) return Promise.reject(new EngineError(`no session ${String(params.session)} is open in this channel`));
    return session.handle(asked);
  }

  private notified(method: string, params: Json): void {
    if (method === "provider.release") return this.providers.release(params);
    if (method !== "session.event") return;
    const given = fields(params);
    this.sessions.get(String(given.session))?.publish(given.event as unknown as SessionEvent);
  }
}

export async function createEngine(options: EngineOptions = {}): Promise<EngineApi> {
  const env: Record<string, string | undefined> = { ...process.env, ...(options.env ?? {}) };
  if (options.home !== undefined) env[`${VARIABLE}_HOME`] = options.home;
  const child = spawn(binary(options), ["--stdio"], { env, stdio: ["pipe", "pipe", "inherit"] });
  const engine = new Engine(child, options.ports ?? standard, options);
  const hello: Json = {
    protocol: PROTOCOL,
    client: options.client ?? { name: `@${NAME}/sdk`, version: VERSION },
    listens: ["*"],
    telemetry: (options.telemetry ?? null) as unknown as Json,
  };
  try {
    engine.welcome = (await engine.peer.request("hello", hello)) as unknown as Welcome;
  } catch (error) {
    child.kill();
    throw error;
  }
  return engine;
}
