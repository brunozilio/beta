import { randomUUID } from "node:crypto";
import { BetaflowError, said } from "./errors";
import { listens } from "./hooked";
import { runId } from "./journals/entries";
import { carried, ending, started, status } from "./outcomes";
import type { Asked, Peer } from "./peer";
import { json } from "./read";
import { Registry } from "./registry";
import { serve, type Served } from "./serving";
import { Steps } from "./stepping";
import { duration } from "./duration";
import type { Carried, Json, LateStep, Outcome, Recovered, StartOptions, Started, Status, Worker, WorkerOptions } from "./types";
import { Wakes } from "./wakes";

type Waiter = { resolve(outcome: Outcome): void; reject(error: Error): void };

export class Runner implements Worker {
  readonly registry: Registry;
  readonly hello: Record<string, Json>;
  private served: Served;
  private wakes = new Wakes();
  private waiters = new Map<string, Waiter[]>();
  private queues = new Map<string, Promise<unknown>>();
  private starting = new Map<string, number>();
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
    if (options.grace !== undefined) this.hello.grace = duration(options.grace, "the worker's grace");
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
    if (typeof params !== "object" || params === null || Array.isArray(params)) return;
    if (method === "step.late") return this.late(params as unknown as LateStep);
    if (method !== "run.note") return;
    const { run, note } = params;
    if (typeof run === "string" && typeof note === "string") this.options.onNote?.(run, note);
  }

  private late(late: LateStep): void {
    if (typeof late.run !== "string" || typeof late.node !== "string") return;
    if (this.options.onLate !== undefined) return this.options.onLate(late);
    const note = `the step ${late.node} (visit ${late.visit}, attempt ${late.attempt}, key ${late.key}) answered after the engine stopped waiting for it; its answer was dropped and the attempt counts as failed`;
    this.options.onNote?.(late.run, note);
  }

  start(workflow: string, input: Json = null, options: StartOptions = {}): Promise<Started> {
    const run = runId(options.id ?? randomUUID());
    const params: Record<string, Json> = { workflow, run, input: json(input, "the run's input") };
    if (options.version !== undefined) params.version = options.version;
    this.open();
    this.starting.set(run, (this.starting.get(run) ?? 0) + 1);
    return this.queued(run, async () => {
      try {
        const answer = started(await this.peer.request("run.start", params));
        this.after(answer.run, answer.outcome);
        return answer;
      } finally {
        const left = (this.starting.get(run) ?? 1) - 1;
        if (left > 0) this.starting.set(run, left);
        else this.starting.delete(run);
      }
    });
  }

  resume(run: string): Promise<Carried> {
    return this.carry("run.resume", { run: runId(run) });
  }

  signal(run: string, name: string, payload: Json = null): Promise<Carried> {
    return this.carry("run.signal", { run: runId(run), name, payload: json(payload, "the signal's payload") });
  }

  cancel(run: string, reason?: string): Promise<Carried> {
    return this.carry("run.cancel", reason === undefined ? { run: runId(run) } : { run: runId(run), reason });
  }

  async query(run: string): Promise<Status> {
    this.open();
    return status(await this.peer.request("run.query", { run: runId(run) }));
  }

  async result(run: string): Promise<Outcome> {
    this.open();
    const id = runId(run);
    let waiter: Waiter | undefined;
    const waiting = new Promise<Outcome>((resolve, reject) => {
      waiter = { resolve, reject };
      this.waiters.set(id, [...(this.waiters.get(id) ?? []), waiter]);
    });
    try {
      const entries = await this.options.journal.read(id);
      const ended = ending(entries);
      if (ended !== null) this.settle(id, ended);
      else if (entries.length === 0 && !this.starting.has(id)) throw new BetaflowError(`the run ${id} has not started; start it first, then ask for its result`);
    } catch (error) {
      this.drop(id, waiter);
      throw error;
    }
    return waiting;
  }

  private drop(run: string, waiter: Waiter | undefined): void {
    const kept = (this.waiters.get(run) ?? []).filter((held) => held !== waiter);
    if (kept.length > 0) this.waiters.set(run, kept);
    else this.waiters.delete(run);
  }

  async recover(): Promise<Recovered[]> {
    this.open();
    const open = await this.options.journal.open();
    const tops = open.filter((run) => !open.some((other) => run.startsWith(`${other}/`)));
    return Promise.all(
      tops.map(async (run): Promise<Recovered> => {
        try {
          const { outcome } = await this.resume(run);
          return outcome === null ? { run } : { run, outcome };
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

  private queued<T>(run: string, work: () => Promise<T>): Promise<T> {
    this.open();
    const before = this.queues.get(run) ?? Promise.resolve();
    const done = before.catch(() => undefined).then(work);
    this.queues.set(run, done);
    void done.catch(() => undefined).then(() => {
      if (this.queues.get(run) === done) this.queues.delete(run);
    });
    return done;
  }

  private async carry(method: string, params: Record<string, Json>): Promise<Carried> {
    this.open();
    const answer = carried(await this.peer.request(method, params));
    if (answer.outcome !== null) this.after(answer.run, answer.outcome);
    return answer;
  }

  private after(run: string, outcome: Outcome): void {
    if (this.closed !== null) return;
    if (outcome.status !== "parked") {
      this.settle(run, outcome);
      return this.parent(run);
    }
    if (outcome.wake === null) return this.wakes.clear(run);
    this.wakes.arm(run, outcome.wake, (due) => {
      this.resume(due).catch((error) => this.options.onNote?.(due, `the worker could not resume the run at its wake: ${said(error)}`));
    });
  }

  private parent(run: string): void {
    const cut = run.lastIndexOf("/");
    if (cut <= 0) return;
    const parent = run.slice(0, cut);
    void Promise.resolve(this.options.journal.read(parent))
      .then((entries) => {
        const owns = entries.some((entry) => entry.event.type === "ChildStarted" && entry.event.run === run);
        if (owns && ending(entries) === null) return this.resume(parent).then(() => undefined);
        return undefined;
      })
      .catch((error) => this.options.onNote?.(parent, `the worker could not carry the parent on after its child ${run} ended: ${said(error)}`));
  }

  private settle(run: string, outcome: Outcome): void {
    this.wakes.clear(run);
    const held = this.waiters.get(run) ?? [];
    this.waiters.delete(run);
    for (const waiter of held) waiter.resolve(outcome);
  }
}
