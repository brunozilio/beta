import { spawn, type ChildProcess } from "node:child_process";
import { VARIABLE } from "../brand";
import { binary } from "../binary";
import { FlowError } from "./errors";
import { Peer, type Asked } from "../peer";
import { object } from "./read";
import type { Engine as EngineApi, EngineOptions, Json, Welcome, Worker, WorkerOptions } from "./types";
import { Runner } from "./worker";

const STOPPING_MS = 5_000;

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
      failure: FlowError,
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
    if (this.runner !== undefined) throw new FlowError("this engine already has a worker; create another engine for another worker");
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
    if (this.runner === undefined) return Promise.reject(new FlowError("no worker answers this engine yet"));
    return this.runner.handle(asked);
  }
}

export async function createEngine(options: EngineOptions = {}): Promise<EngineApi> {
  const env: Record<string, string | undefined> = { ...process.env, ...(options.env ?? {}) };
  if (options.home !== undefined) env[`${VARIABLE}_HOME`] = options.home;
  const child = spawn(binary(options), ["--runs"], { env, stdio: ["pipe", "pipe", "inherit"] });
  const engine = new Engine(child);
  await new Promise<void>((ready, failed) => {
    child.on("spawn", () => ready());
    child.on("error", (error) => failed(new FlowError(`the engine could not start: ${error.message}`)));
  });
  return engine;
}
