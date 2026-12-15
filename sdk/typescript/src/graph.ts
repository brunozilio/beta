import { BetaflowError } from "./errors";
import type { Definition, Node, StepFunction, StepFunctions, Workflow } from "./types";

export interface Reference {
  from: string;
  to: string;
  as: string;
}

export class Graph {
  readonly nodes: Node[] = [];
  readonly functions = new Map<string, StepFunction>();
  readonly children: Workflow[] = [];
  readonly references: Reference[] = [];

  constructor(readonly workflow: string) {}

  add(node: Node, fn?: StepFunction): void {
    const id: unknown = node.id;
    if (typeof id !== "string" || id.trim().length === 0) {
      throw new BetaflowError(`${this.workflow}: a node's id must be non-empty text`);
    }
    if (id.includes("/")) {
      throw new BetaflowError(`${this.workflow}: node "${id}" has a / in its id, which child run ids use as a separator; remove it`);
    }
    if (this.nodes.some((held) => held.id === id)) {
      throw new BetaflowError(`${this.workflow}: node "${id}" appears twice; give each node its own id`);
    }
    if (node.kind === "step" && typeof fn !== "function") {
      throw new BetaflowError(`${this.workflow}: the step "${id}" has no function; pass one as its second argument`);
    }
    this.nodes.push(node);
    if (fn !== undefined) this.functions.set(id, fn);
  }

  node(id: string): Node {
    const found = this.nodes.find((node) => node.id === id);
    if (found === undefined) throw new BetaflowError(`${this.workflow}: no node "${id}" was added`);
    return found;
  }

  refer(from: string, to: string, as: string): void {
    if (typeof to !== "string" || to.length === 0) {
      throw new BetaflowError(`${this.workflow}: node "${from}" names no node as its ${as}; give a node id`);
    }
    this.references.push({ from, to, as });
  }

  checked(): void {
    for (const reference of this.references) {
      if (!this.nodes.some((node) => node.id === reference.to)) {
        throw new BetaflowError(
          `${this.workflow}: node "${reference.from}" names "${reference.to}" as its ${reference.as}, but no node has that id; add it or fix the name`,
        );
      }
    }
  }

  definition(version: number, start: string | undefined, maxTransitions: number | undefined): Definition {
    if (start === undefined) throw new BetaflowError(`${this.workflow}: the workflow has no node; add a step`);
    this.checked();
    const written: Definition = { name: this.workflow, version, start, nodes: JSON.parse(JSON.stringify(this.nodes)) as Node[] };
    if (maxTransitions !== undefined) written.max_transitions = maxTransitions;
    return written;
  }

  steps(): StepFunctions {
    return Object.fromEntries(this.functions);
  }
}
