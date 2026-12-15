import { BetaflowError, FatalError, said } from "./errors";
import type { Peer } from "./peer";
import { isObject, json, name, object, text, whole, wholeOrNull } from "./read";
import { spanned } from "./spans";
import type { Failure, Json, State, StepContext, StepFunction } from "./types";

const LONGEST_MESSAGE = 64 * 1024;

export interface StepCall {
  run: string;
  workflow: string;
  version: number;
  node: string;
  visit: number;
  attempt: number;
  key: string;
  input: Json;
  state: State;
  timeout: number | null;
  trace: string;
  span: string;
}

export function stepCall(value: Json): StepCall {
  const given = object(value, "step.run's params");
  return {
    run: name(given.run, "step.run's run"),
    workflow: name(given.workflow, "step.run's workflow"),
    version: whole(given.version, "step.run's version"),
    node: name(given.node, "step.run's node"),
    visit: whole(given.visit, "step.run's visit"),
    attempt: whole(given.attempt, "step.run's attempt"),
    key: name(given.key, "step.run's key"),
    input: given.input ?? null,
    state: object(given.state, "step.run's state") as unknown as State,
    timeout: wholeOrNull(given.timeout, "step.run's timeout"),
    trace: given.trace === undefined || given.trace === null ? "" : text(given.trace, "step.run's trace"),
    span: given.span === undefined || given.span === null ? "" : text(given.span, "step.run's span"),
  };
}

function shortened(message: string): string {
  const kept = message.length > 0 ? message : "the step failed without saying why";
  return kept.length > LONGEST_MESSAGE ? `${kept.slice(0, LONGEST_MESSAGE)}...` : kept;
}

function failed(error: unknown, signal: AbortSignal): Failure {
  if (error instanceof FatalError) return { message: shortened(error.message), fatal: true, kind: error.kind };
  if (signal.aborted) return { message: shortened(said(signal.reason)), kind: "cancelled" };
  return { message: shortened(said(error)), kind: "error" };
}

function aborted(signal: AbortSignal): Promise<never> {
  return new Promise((_, reject) => signal.addEventListener("abort", () => reject(signal.reason), { once: true }));
}

export class Steps {
  private running = new Map<string, AbortController>();

  constructor(private peer: Peer, private traced: boolean) {}

  async run(within: number, call: StepCall, fn: StepFunction | undefined): Promise<Json> {
    if (fn === undefined) {
      throw new BetaflowError(`this worker has no function for the step ${call.node} of ${call.workflow} version ${call.version}; give the worker that workflow`);
    }
    const controller = new AbortController();
    this.running.set(call.key, controller);
    const filing = { peer: this.peer, within, traced: this.traced, run: call.run, workflow: call.workflow, version: call.version };
    const context: StepContext = {
      runId: call.run,
      workflow: call.workflow,
      version: call.version,
      node: call.node,
      visit: call.visit,
      attempt: call.attempt,
      idempotencyKey: call.key,
      state: call.state,
      timeout: call.timeout,
      signal: controller.signal,
      traceId: call.trace,
      spanId: call.span,
      span: (named, attributes, work) => spanned(filing, named, attributes, work),
    };
    try {
      const output = await Promise.race([Promise.resolve().then(() => fn(call.input, context)), aborted(controller.signal)]);
      return { output: json(output, `the output of the step ${call.node}`) };
    } catch (error) {
      return { failure: failed(error, controller.signal) as unknown as Json };
    } finally {
      this.running.delete(call.key);
    }
  }

  cancel(params: Json): void {
    const given = object(params, "step.cancel's params");
    const key = text(given.key, "step.cancel's key");
    const why = isObject(given.failure) && typeof given.failure.message === "string" ? given.failure.message : "the engine cancelled it";
    this.running.get(key)?.abort(new BetaflowError(`the attempt ${given.attempt} of ${given.node} was cancelled: ${why}`));
  }

  abortAll(reason: string): void {
    for (const controller of this.running.values()) controller.abort(new BetaflowError(reason));
  }
}
