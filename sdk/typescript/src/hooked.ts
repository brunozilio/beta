import { BetaflowError, said } from "./errors";
import { failure } from "./outcomes";
import type { Peer } from "./peer";
import { name, object, text, whole } from "./read";
import { spanned } from "./spans";
import type { Hook, HookContext, HookEvent, HookEventName, HookResult, Json, Update } from "./types";

export const EVENTS: HookEventName[] = ["RunStart", "PreStep", "PostStep", "StepError", "Transition", "Parked", "Resumed", "RunEnd"];
const TAKES: Partial<Record<HookEventName, "input" | "output" | "failure">> = { RunStart: "input", PreStep: "input", PostStep: "output", StepError: "failure" };

export function listens(hooks: Hook[]): Json[] {
  const events: HookEventName[] = [];
  for (const hook of hooks) {
    if (!EVENTS.includes(hook?.event)) throw new BetaflowError(`a hook listens to ${String(hook?.event)}; use one of ${EVENTS.join(", ")}`);
    if (typeof hook.run !== "function") throw new BetaflowError(`a hook of ${hook.event} has no run function`);
    if (!events.includes(hook.event)) events.push(hook.event);
  }
  return events.map((event) => {
    const mine = hooks.filter((hook) => hook.event === event);
    if (mine.some((hook) => hook.steps === undefined)) return event;
    return { event, steps: [...new Set(mine.flatMap((hook) => hook.steps ?? []))] };
  });
}

function update(value: unknown, event: HookEventName): Update | undefined {
  if (value === undefined || value === null) return undefined;
  const given = object(value, "the hook's update");
  const keys = Object.keys(given);
  const takes = TAKES[event];
  if (keys.length !== 1 || keys[0] !== takes) {
    throw new BetaflowError(`a ${event} hook's update ${takes === undefined ? "is not taken" : `is { ${takes} }`}`);
  }
  if (takes === "failure") return { failure: failure(given.failure, "the hook's failure") };
  return { [takes]: given[takes] ?? null } as Update;
}

function result(value: unknown, event: HookEventName): HookResult {
  if (value === undefined || value === null) return {};
  const given = object(value, "the hook's result");
  const read: HookResult = {};
  if (given.block !== undefined && given.block !== null) read.block = text(given.block, "the hook's block");
  const changed = update(given.update, event);
  if (changed !== undefined) read.update = changed;
  if (given.notes !== undefined) read.notes = (Array.isArray(given.notes) ? given.notes : [given.notes]).map((note) => text(note, "a hook's note"));
  return read;
}

function context(value: Json, peer: Peer, within: number, traced: boolean): HookContext {
  const given = object(value, "hook.run's context");
  const run = name(given.run, "the context's run");
  const workflow = name(given.workflow, "the context's workflow");
  const version = whole(given.version, "the context's version");
  const filing = { peer, within, traced, run, workflow, version };
  return {
    run,
    workflow,
    version,
    node: given.node === null || given.node === undefined ? null : name(given.node, "the context's node"),
    visit: whole(given.visit, "the context's visit"),
    attempt: whole(given.attempt, "the context's attempt"),
    traceId: typeof given.trace === "string" ? given.trace : "",
    spanId: typeof given.span === "string" ? given.span : "",
    span: (named, attributes, work) => spanned(filing, named, attributes, work),
  };
}

export async function hooked(hooks: Hook[], within: number, params: Json, peer: Peer, traced: boolean): Promise<Json> {
  const given = object(params, "hook.run's params");
  let event = object(given.event, "hook.run's event") as unknown as HookEvent;
  if (!EVENTS.includes(event.type)) throw new BetaflowError(`hook.run's event ${String(event.type)} is unknown to this SDK`);
  const ctx = context(given.context ?? null, peer, within, traced);
  const notes: string[] = [];
  let changed: Update | undefined;
  for (const hook of hooks) {
    if (hook.event !== event.type) continue;
    if (hook.steps !== undefined && (ctx.node === null || !hook.steps.includes(ctx.node))) continue;
    let answer: HookResult;
    try {
      answer = result(await hook.run(event, ctx), event.type);
    } catch (error) {
      if (event.type === "PreStep") return { block: `a PreStep hook failed: ${said(error)}`, notes };
      notes.push(`a ${event.type} hook failed: ${said(error)}`);
      continue;
    }
    notes.push(...(answer.notes ?? []));
    if (answer.block !== undefined) return { block: answer.block, notes };
    if (answer.update !== undefined) {
      changed = answer.update;
      event = { ...event, ...answer.update } as HookEvent;
    }
  }
  const answer: { [key: string]: Json } = { notes };
  if (changed !== undefined) answer.update = changed as unknown as Json;
  return answer;
}
