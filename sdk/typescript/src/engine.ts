import { spawn, type ChildProcess } from "node:child_process";
import { accessSync, constants } from "node:fs";
import { delimiter, join } from "node:path";
import { NAME, VARIABLE, VERSION } from "./brand";
import { declare } from "./declare";
import { BetaError, PROTOCOL } from "./errors";
import { Peer, type Asked } from "./peer";
import { ports as standard } from "./ports";
import { Providers } from "./providers";
import { Session } from "./session";
import { quiet, root } from "./span";
import type { Engine as EngineApi, EngineOptions, Json, Ports, SessionEvent, SessionOptions, Span, Transport, Welcome } from "./types";

type Fields = { [key: string]: Json };

function fields(value: Json): Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}

function runnable(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

export function onPath(program: string, path: string | undefined, found = runnable): string | undefined {
  const folders = (path ?? "").split(delimiter).filter((folder) => folder.length > 0);
  return folders.map((folder) => join(folder, program)).find((candidate) => found(candidate));
}

export function binary(transport: Extract<Transport, { kind: "stdio" }>, env = process.env, platform = `${process.platform}-${process.arch}`): string {
  if (transport.binary !== undefined) return transport.binary;
  const chosen = env[`${VARIABLE}_BINARY`];
  if (chosen !== undefined && chosen.length > 0) return chosen;
  const name = `@${NAME}/sdk-${platform}`;
  try {
    return require.resolve(`${name}/bin/${NAME}-engine`);
  } catch {
    const installed = onPath(`${NAME}-engine`, env.PATH);
    if (installed !== undefined) return installed;
    throw new BetaError(
      `no engine for ${platform}: install ${name}, run make compile in the engine's repository to put ${NAME}-engine on the PATH, set ${VARIABLE}_BINARY to a ${NAME}-engine program, or pass transport.binary`,
    );
  }
}

class Engine implements EngineApi {
  welcome!: Welcome;
  readonly peer: Peer;
  private sessions = new Map<string, Session>();
  private providers: Providers;

  constructor(private child: ChildProcess, private ports: Ports, private traced: boolean) {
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
    if (!this.traced) return quiet();
    return root((span) => this.peer.notify("telemetry.span", { span }), name, attributes);
  }

  async session(options: SessionOptions): Promise<Session> {
    const id = options.id ?? `${String(this.ports.clock.nowMs()).padStart(13, "0")}-${this.ports.random.token(6)}`;
    if (this.sessions.has(id)) throw new BetaError(`the session ${id} is already open here`);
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

  async close(): Promise<void> {
    for (const session of [...this.sessions.values()]) await session.close().catch(() => undefined);
    this.child.stdin.end();
  }

  private handle(asked: Asked): Promise<Json> {
    const params = fields(asked.params);
    if (params.provider !== undefined && params.call !== undefined) return this.providers.call(asked.method, asked.params);
    const session = this.sessions.get(String(params.session));
    if (session === undefined) return Promise.reject(new BetaError(`no session ${String(params.session)} is open in this channel`));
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
  const transport = options.transport ?? { kind: "stdio" };
  if (transport.kind !== "stdio") {
    throw new BetaError("the engine speaks over its standard input and output; leave transport out or give kind stdio, and bridge them to any other transport in the channel");
  }
  const env: Record<string, string | undefined> = { ...process.env, ...(transport.env ?? {}) };
  if (transport.home !== undefined) env[`${VARIABLE}_HOME`] = transport.home;
  const child = spawn(binary(transport), ["--stdio"], { env, stdio: ["pipe", "pipe", "inherit"] });
  const engine = new Engine(child, options.ports ?? standard, options.telemetry !== undefined);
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
