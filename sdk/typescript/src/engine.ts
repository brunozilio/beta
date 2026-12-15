import { spawn, type ChildProcess } from "node:child_process";
import { accessSync, constants } from "node:fs";
import { delimiter, join } from "node:path";
import { NAME, VARIABLE } from "./brand";
import { BetaflowError } from "./errors";
import { Peer, type Asked } from "./peer";
import { object } from "./read";
import type { Engine as EngineApi, EngineOptions, Json, Welcome, Worker, WorkerOptions } from "./types";
import { Runner } from "./worker";

const STOPPING_MS = 5_000;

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

export function binary(options: Pick<EngineOptions, "binary">, env = process.env, platform = `${process.platform}-${process.arch}`): string {
  if (options.binary !== undefined) return options.binary;
  const chosen = env[`${VARIABLE}_BINARY`];
  if (chosen !== undefined && chosen.length > 0) return chosen;
  const name = `@${NAME}/sdk-${platform}`;
  try {
    return require.resolve(`${name}/bin/${NAME}-engine`);
  } catch {
    const installed = onPath(`${NAME}-engine`, env.PATH);
    if (installed !== undefined) return installed;
    throw new BetaflowError(
      `no engine for ${platform}: install ${name}, run make compile in the engine's repository to put ${NAME}-engine on the PATH, set ${VARIABLE}_BINARY to a ${NAME}-engine program, or pass binary`,
    );
  }
}

function welcomed(value: Json): Welcome {
  const given = object(value, "the engine's welcome");
  const engine = object(given.engine, "the engine's welcome.engine");
  return {
    protocol: Number(given.protocol),
    engine: { name: String(engine.name), version: String(engine.version), build: String(engine.build) },
    home: String(given.home),
  };
}

class Engine implements EngineApi {
  welcome: Welcome | undefined;
  readonly peer: Peer;
  private runner: Runner | undefined;
  private exited: Promise<void>;

  constructor(private child: ChildProcess) {
    this.peer = new Peer({
      write: (line) => void child.stdin.write(line),
      handle: (asked) => this.handle(asked),
      notified: (method, params) => this.runner?.notified(method, params),
    });
    child.stdout.on("data", (chunk) => this.peer.receive(chunk));
    this.exited = new Promise((done) => {
      child.on("exit", (code) => {
        const reason = `the engine stopped (exit ${String(code)}); create the engine again`;
        this.peer.close(reason);
        void this.runner?.close(reason);
        done();
      });
    });
    child.on("error", (error) => this.peer.close(`the engine could not start: ${error.message}`));
    child.stdin.on("error", () => undefined);
  }

  get pid(): number | undefined {
    return this.child.pid;
  }

  async worker(options: WorkerOptions): Promise<Worker> {
    if (this.runner !== undefined) throw new BetaflowError("this engine already has a worker; create another engine for another worker");
    const runner = new Runner(this.peer, options);
    this.runner = runner;
    this.welcome = welcomed(await this.peer.request("hello", runner.hello));
    await this.peer.request("workflow.register", { definitions: runner.registry.definitions as unknown as Json });
    return runner;
  }

  async close(): Promise<void> {
    await this.runner?.close();
    this.child.stdin.end();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const late = new Promise<void>((done) => {
      timer = setTimeout(() => {
        this.child.kill();
        done();
      }, STOPPING_MS);
    });
    await Promise.race([this.exited, late]);
    clearTimeout(timer);
  }

  private handle(asked: Asked): Promise<Json> {
    if (this.runner === undefined) return Promise.reject(new BetaflowError("no worker answers this engine yet"));
    return this.runner.handle(asked);
  }
}

export async function createEngine(options: EngineOptions = {}): Promise<EngineApi> {
  const env: Record<string, string | undefined> = { ...process.env, ...(options.env ?? {}) };
  if (options.home !== undefined) env[`${VARIABLE}_HOME`] = options.home;
  const child = spawn(binary(options), ["--stdio"], { env, stdio: ["pipe", "pipe", "inherit"] });
  const engine = new Engine(child);
  await new Promise<void>((ready, failed) => {
    child.on("spawn", () => ready());
    child.on("error", (error) => failed(new BetaflowError(`the engine could not start: ${error.message}`)));
  });
  return engine;
}
