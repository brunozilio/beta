import { randomUUID } from "node:crypto";
import { BetaflowError, said } from "./errors";
import { listens } from "./hooked";
import { runId } from "./journals/entries";
import { ending, started, status } from "./outcomes";
import type { Asked, Peer } from "./peer";
import { json } from "./read";
import { Registry } from "./registry";
import { serve, type Served } from "./serving";
import { Steps } from "./stepping";
import type { Json, Outcome, Recovered, StartOptions, Started, Status, Worker, WorkerOptions } from "./types";
import { Wakes } from "./wakes";

type Waiter = { resolve(outcome: Outcome): void; reject(error: Error): void };

export class Runner implements Worker {
  readonly registry: Registry;
  readonly hello: Json;
  private served: Served;
  private wakes = new Wakes();
  private waiters = new Map<string, Waiter[]>();
  private queues = new Map<string, Promise<unknown>>();
  private closed: string | null = null;

  constructor(private peer: Peer, private options: WorkerOptions) {
    this.registry = new Registry(options.workflows);
    const hooks = options.hooks ?? [];
    const traced = options.telemetry !== undefined;
    this.hello = {
      protocol: 1,
      listens: listens(hooks),
      telemetry: (options.telemetry ?? null) as unknown as Json,
      breakers: options.breakers !== undefined,
    };
    this.served = {
      peer,
      journal: options.journal,
      hooks,
      breakers: options.breakers,
      steps: new Steps(peer, traced),
      traced,
      find: (workflow, version, node) => this.registry.find(workflow, version, node),
    };
  }

  handle(asked: Asked): Promise<Json> {
    return serve(this.served, asked);
  }

  notified(method: string, params: Json): void {
    if (method === "step.cancel") this.served.steps.cancel(params);
    if (method !== "run.note" || typeof params !== "object" || params === null || Array.isArray(params)) return;
    const { run, note } = params;
    if (typeof run === "string" && typeof note === "string") this.options.onNote?.(run, note);
  }

  start(workflow: string, input: Json = null, options: StartOptions = {}): Promise<Started> {
    const run = runId(options.id ?? randomUUID());
    const params: Record<string, Json> = { workflow, run, input: json(input, "the run's input") };
    if (options.version !== undefined) params.version = options.version;
    return this.call(run, "run.start", params);
  }

  resume(run: string): Promise<Started> {
    return this.call(runId(run), "run.resume", { run });
  }

  signal(run: string, name: string, payload: Json = null): Promise<Started> {
    return this.call(runId(run), "run.signal", { run, name, payload: json(payload, "the signal's payload") });
  }

  cancel(run: string, reason?: string): Promise<Started> {
    return this.call(runId(run), "run.cancel", reason === undefined ? { run } : { run, reason });
  }

  async query(run: string): Promise<Status> {
    this.open();
    return status(await this.peer.request("run.query", { run: runId(run) }));
  }

  async result(run: string): Promise<Outcome> {
    this.open();
    const waiting = new Promise<Outcome>((resolve, reject) => {
      const held = this.waiters.get(runId(run)) ?? [];
      held.push({ resolve, reject });
      this.waiters.set(run, held);
    });
    const ended = ending(await this.options.journal.read(run));
    if (ended !== null) this.settle(run, ended);
    return waiting;
  }

  async recover(): Promise<Recovered[]> {
    this.open();
    const open = await this.options.journal.open();
    const tops = open.filter((run) => !open.some((other) => run.startsWith(`${other}/`)));
    return Promise.all(
      tops.map(async (run): Promise<Recovered> => {
        try {
          return { run, outcome: (await this.resume(run)).outcome };
        } catch (error) {
          return { run, error: said(error) };
        }
      }),
    );
  }

  async close(reason = "the worker was closed"): Promise<void> {
    if (this.closed !== null) return;
    this.closed = reason;
    this.wakes.clearAll();
    this.served.steps.abortAll(reason);
    for (const held of this.waiters.values()) for (const waiter of held) waiter.reject(new BetaflowError(reason));
    this.waiters.clear();
  }

  private open(): void {
    if (this.closed !== null) throw new BetaflowError(`${this.closed}; create a new engine and worker`);
  }

  private call(run: string, method: string, params: Record<string, Json>): Promise<Started> {
    this.open();
    const before = this.queues.get(run) ?? Promise.resolve();
    const work = before.catch(() => undefined).then(async () => {
      const answer = started(await this.peer.request(method, params));
      this.after(answer);
      return answer;
    });
    this.queues.set(run, work);
    void work.catch(() => undefined).then(() => {
      if (this.queues.get(run) === work) this.queues.delete(run);
    });
    return work;
  }

  private after(answer: Started): void {
    if (this.closed !== null) return;
    const outcome = answer.outcome;
    if (outcome.status !== "parked") return this.settle(answer.run, outcome);
    if (outcome.wake === null) return this.wakes.clear(answer.run);
    this.wakes.arm(answer.run, outcome.wake, (run) => {
      this.resume(run).catch((error) => this.options.onNote?.(run, `the worker could not resume the run at its wake: ${said(error)}`));
    });
  }

  private settle(run: string, outcome: Outcome): void {
    this.wakes.clear(run);
    const held = this.waiters.get(run) ?? [];
    this.waiters.delete(run);
    for (const waiter of held) waiter.resolve(outcome);
  }
}
