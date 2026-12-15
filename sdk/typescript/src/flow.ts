import { statePath } from "./conditions";
import { duration } from "./duration";
import { BetaflowError } from "./errors";
import { Graph } from "./graph";
import { policy } from "./policy";
import type {
  BranchCase, BranchFlow, BranchNode, BranchOptions, Duration, Flow, Node, ParallelOptions, SignalNode, SignalOptions, StepFunction,
  StepNode, StepOptions, SubNode, SubOptions, SubTarget, UndoOptions, Workflow,
} from "./types";

interface Open {
  id: string;
  field: "next" | "otherwise";
}

function isWorkflow(value: unknown): value is Workflow {
  return typeof value === "object" && value !== null && typeof (value as Workflow).definition === "function";
}

export class FlowBuilder implements Flow<FlowBuilder> {
  protected open: Open | null = null;
  protected first: string | undefined;

  constructor(protected readonly graph: Graph) {}

  step(id: string, fn: StepFunction, options: StepOptions = {}): this {
    const node: StepNode = { id, kind: "step" };
    const written = policy(options, `the step "${id}"`);
    if (written !== undefined) node.policy = written;
    if (options.onError !== undefined) {
      this.graph.refer(id, options.onError, "onError");
      node.on_error = options.onError;
    }
    this.add(node, fn);
    if (options.undo !== undefined) node.undo = this.undo(id, options.undo);
    return this;
  }

  parallel(id: string, branches: Record<string, (branch: BranchFlow) => BranchFlow>, options: ParallelOptions = {}): this {
    const entries = Object.entries(branches ?? {});
    if (entries.length === 0) throw new BetaflowError(`${this.graph.workflow}: the parallel "${id}" needs at least one branch`);
    const heads: string[] = [];
    this.add({ id, kind: "parallel", branches: heads, ...(options.join === undefined ? {} : { join: options.join }) });
    for (const [label, build] of entries) {
      if (typeof build !== "function") {
        throw new BetaflowError(`${this.graph.workflow}: the branch "${label}" of "${id}" must be a function that adds its nodes`);
      }
      const flow = new FlowBuilder(this.graph);
      build(flow);
      heads.push(flow.ended(`the branch "${label}" of "${id}"`));
    }
    return this;
  }

  branch(id: string, cases: BranchCase[], options: BranchOptions = {}): this {
    if (!Array.isArray(cases) || cases.length === 0) {
      throw new BetaflowError(`${this.graph.workflow}: the branch "${id}" needs at least one case; use a step's next to go on without one`);
    }
    const node: BranchNode = { id, kind: "branch", cases: [] };
    for (const [index, given] of cases.entries()) {
      if (typeof given?.when !== "object" || given.when === null) {
        throw new BetaflowError(`${this.graph.workflow}: case ${index + 1} of the branch "${id}" has no condition; build one with eq, gt, exists, all...`);
      }
      this.graph.refer(id, given.to, `case ${index + 1}`);
      node.cases.push({ when: given.when, to: given.to });
    }
    if (options.otherwise !== undefined) {
      this.graph.refer(id, options.otherwise, "otherwise");
      node.otherwise = options.otherwise;
    }
    this.add(node);
    if (options.otherwise === undefined) this.open = { id, field: "otherwise" };
    else this.open = null;
    return this;
  }

  sleep(id: string, length: Duration): this {
    return this.add({ id, kind: "sleep", duration: duration(length, `the sleep "${id}"`) });
  }

  until(id: string, at: Date | number | string): this {
    let moment: number | string;
    if (at instanceof Date) moment = at.getTime();
    else if (typeof at === "string") moment = statePath(at);
    else moment = at;
    if (typeof moment === "number" && !Number.isSafeInteger(moment)) {
      throw new BetaflowError(`${this.graph.workflow}: the until "${id}" needs a valid date, a time in ms or a state path`);
    }
    return this.add({ id, kind: "until", at: moment });
  }

  waitForSignal(id: string, name: string, options: SignalOptions = {}): this {
    if (typeof name !== "string" || name.length === 0) throw new BetaflowError(`${this.graph.workflow}: the signal wait "${id}" needs a signal name`);
    const node: SignalNode = { id, kind: "signal", name };
    if (options.timeout !== undefined) node.timeout = duration(options.timeout, `the timeout of "${id}"`);
    return this.add(node);
  }

  sub(id: string, target: Workflow | SubTarget, options: SubOptions = {}): this {
    const given = isWorkflow(target) ? { workflow: target } : target;
    const child = given?.workflow;
    if (isWorkflow(child)) this.graph.children.push(child);
    const workflow = isWorkflow(child) ? child.name : child;
    const version = given?.version ?? (isWorkflow(child) ? child.version : 1);
    if (typeof workflow !== "string" || workflow.length === 0) {
      throw new BetaflowError(`${this.graph.workflow}: the sub "${id}" needs a workflow, or its name and version`);
    }
    const node: SubNode = { id, kind: "sub", workflow, version };
    if (options.onError !== undefined) {
      this.graph.refer(id, options.onError, "onError");
      node.on_error = options.onError;
    }
    return this.add(node);
  }

  goto(target: string): this {
    if (this.open === null) {
      throw new BetaflowError(`${this.graph.workflow}: goto("${target}") follows no node it could send on; call it right after the node to send`);
    }
    this.graph.refer(this.open.id, target, "goto");
    this.link(this.open, target);
    this.open = null;
    return this;
  }

  ended(what: string): string {
    if (this.first === undefined) throw new BetaflowError(`${this.graph.workflow}: ${what} adds no node; add at least one`);
    if (this.open?.field === "otherwise") {
      throw new BetaflowError(`${this.graph.workflow}: the branch "${this.open.id}" in ${what} has no otherwise and no node after it; give it otherwise`);
    }
    return this.first;
  }

  private add(node: Node, fn?: StepFunction): this {
    this.graph.add(node, fn);
    if (this.open !== null) this.link(this.open, node.id);
    this.first ??= node.id;
    this.open = { id: node.id, field: "next" };
    return this;
  }

  private link(open: Open, to: string): void {
    const node = this.graph.node(open.id) as Node & { next?: string; otherwise?: string };
    if (open.field === "otherwise") node.otherwise = to;
    else node.next = to;
  }

  private undo(step: string, given: StepFunction | UndoOptions): string {
    const options: UndoOptions = typeof given === "function" ? { fn: given } : given;
    const id = options.id ?? `undo-${step}`;
    const node: StepNode = { id, kind: "step" };
    const written = policy(options, `the undo "${id}"`);
    if (written !== undefined) node.policy = written;
    this.graph.add(node, options.fn);
    return id;
  }
}
