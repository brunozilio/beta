import { BetaflowError } from "./errors";
import type { Definition, StepFunction, Workflow } from "./types";

export class Registry {
  readonly definitions: Definition[] = [];
  private functions = new Map<string, Record<string, StepFunction>>();

  constructor(workflows: Workflow[]) {
    if (!Array.isArray(workflows) || workflows.length === 0) {
      throw new BetaflowError("a worker needs at least one workflow; build one with workflow() or defineWorkflow()");
    }
    const seen = new Set<Workflow>();
    const visit = (given: Workflow) => {
      if (seen.has(given)) return;
      seen.add(given);
      this.add(given);
      given.children().forEach(visit);
    };
    workflows.forEach(visit);
  }

  find(workflow: string, version: number, node: string): StepFunction | undefined {
    const steps = this.functions.get(`${workflow}@${version}`);
    return steps !== undefined && Object.hasOwn(steps, node) ? steps[node] : undefined;
  }

  private add(given: Workflow): void {
    const definition = given.definition();
    const key = `${definition.name}@${definition.version}`;
    const held = this.definitions.find((other) => `${other.name}@${other.version}` === key);
    if (held !== undefined) {
      if (JSON.stringify(held) !== JSON.stringify(definition)) {
        throw new BetaflowError(`${definition.name} version ${definition.version} is given twice with different nodes; raise the version of the newer`);
      }
      return;
    }
    this.definitions.push(definition);
    this.functions.set(key, given.steps());
  }
}
