import { BetaflowError } from "./errors";
import { FlowBuilder } from "./flow";
import { Graph } from "./graph";
import type { Definition, StepFunctions, Workflow, WorkflowBuilder, WorkflowOptions } from "./types";

class Builder extends FlowBuilder implements WorkflowBuilder {
  readonly version: number;
  private readonly maxTransitions: number | undefined;

  constructor(readonly name: string, options: WorkflowOptions) {
    super(new Graph(name));
    this.version = options.version ?? 1;
    this.maxTransitions = options.maxTransitions;
    if (!Number.isSafeInteger(this.version) || this.version < 1) {
      throw new BetaflowError(`${name}: the version must be a whole number from 1`);
    }
    const most = this.maxTransitions;
    if (most !== undefined && (!Number.isSafeInteger(most) || most < 1)) {
      throw new BetaflowError(`${name}: maxTransitions must be a whole number from 1`);
    }
  }

  definition(): Definition {
    const start = this.ended("the workflow");
    return this.graph.definition(this.version, start, this.maxTransitions);
  }

  steps(): StepFunctions {
    return this.graph.steps();
  }

  children(): Workflow[] {
    return [...this.graph.children];
  }
}

export function workflow(name: string, options: WorkflowOptions = {}): WorkflowBuilder {
  if (typeof name !== "string" || name.trim().length === 0 || name.length > 128) {
    throw new BetaflowError("a workflow's name must be 1 to 128 characters");
  }
  return new Builder(name, options);
}
