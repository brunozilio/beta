import { BetaflowError } from "./errors";
import { isObject } from "./read";
import type { Definition, StepFunctions, Workflow } from "./types";

export function defineWorkflow(given: Definition, functions: StepFunctions): Workflow {
  if (!isObject(given) || typeof given.name !== "string" || !Array.isArray(given.nodes)) {
    throw new BetaflowError("defineWorkflow takes a definition with a name, a version and its nodes");
  }
  const copy = JSON.parse(JSON.stringify(given)) as Definition;
  const name = copy.name;
  if (!Number.isSafeInteger(copy.version) || copy.version < 1) {
    throw new BetaflowError(`${name}: the version must be a whole number from 1`);
  }
  const ids = copy.nodes.map((node) => (isObject(node) ? node.id : undefined));
  const steps = copy.nodes.filter((node) => isObject(node) && node.kind === "step").map((node) => node.id);
  const kept: StepFunctions = {};
  for (const id of steps) {
    const fn = functions?.[id];
    if (typeof fn !== "function") throw new BetaflowError(`${name}: the step "${id}" has no function; add it to the steps given`);
    kept[id] = fn;
  }
  for (const id of Object.keys(functions ?? {})) {
    if (!steps.includes(id)) {
      const what = ids.includes(id) ? "is not a step node" : "is not a node of the definition";
      throw new BetaflowError(`${name}: the function "${id}" ${what}; remove it or fix its name`);
    }
  }
  return {
    name,
    version: copy.version,
    definition: () => JSON.parse(JSON.stringify(copy)) as Definition,
    steps: () => ({ ...kept }),
    children: () => [],
  };
}
