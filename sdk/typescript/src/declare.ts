import { EngineError } from "./errors";
import type { Agent, AnyHook, Json, Provider, SessionOptions, Skill, Tool } from "./types";
import * as wire from "./wire";

export interface Declared {
  numbering: Hooks;
  hooks: Map<string, AnyHook>;
  tools: Map<string, Tool<any>>;
  skills: Map<string, Skill>;
  agents: Map<string, Agent>;
  providers: Provider[];
  params: Json;
}

function once<T extends { name: string }>(kept: Map<string, T>, kind: string, item: T): void {
  const found = kept.get(item.name);
  if (found !== undefined && found !== item) {
    throw new EngineError(`two ${kind}s are named ${item.name}; give each its own name`);
  }
  kept.set(item.name, item);
}

function reached(main: Agent): Agent[] {
  const agents = new Map<string, Agent>();
  const waiting = [main];
  while (waiting.length > 0) {
    const agent = waiting.shift() as Agent;
    if (agents.get(agent.name) === agent) continue;
    once(agents, "agent", agent);
    waiting.push(...(agent.subagents ?? []));
  }
  return [...agents.values()];
}

export class Hooks {
  kept = new Map<string, AnyHook>();
  private next = 0;

  declare(hook: AnyHook): Json {
    this.next += 1;
    const id = String(this.next);
    this.kept.set(id, hook);
    return { id, name: hook.name, event: hook.event, tools: hook.tools ?? null, agents: hook.agents ?? "all" };
  }
}

export function declaredAgent(agent: Agent, hooks: Hooks): Json {
  const provider = agent.model.provider;
  return {
    name: agent.name,
    description: agent.description,
    instructions: agent.instructions,
    model: `${provider.id}:${agent.model.id}`,
    effort: agent.model.effort,
    tools: names(agent.tools),
    skills: names(agent.skills),
    subagents: names(agent.subagents),
    fork: agent.fork ?? false,
    read_only: agent.readOnly ?? false,
    hooks: (agent.hooks ?? []).map((hook) => hooks.declare(hook)),
  };
}

export function replacing(declared: Declared, agent: Agent): Json {
  const unknown = [
    ...(agent.tools ?? []).filter((tool) => declared.tools.get(tool.name) !== tool).map((tool) => `the tool ${tool.name}`),
    ...(agent.skills ?? []).filter((skill) => declared.skills.get(skill.name) !== skill).map((skill) => `the skill ${skill.name}`),
    ...(agent.subagents ?? []).filter((each) => declared.agents.get(each.name) !== each).map((each) => `the agent ${each.name}`),
    ...(declared.providers.includes(agent.model.provider) ? [] : [`the provider ${agent.model.provider.id}`]),
  ];
  if (unknown.length > 0) {
    throw new EngineError(`${unknown.join(", ")} was not declared when the session opened; open the session again with resume to bring it`);
  }
  return declaredAgent(agent, declared.numbering);
}

function names(items: { name: string }[] | undefined): Json {
  return (items ?? []).map((item) => item.name);
}

export function declare(options: SessionOptions, own: AnyHook[], id: string, attended: boolean): Declared {
  const agents = reached(options.agent);
  const tools = new Map<string, Tool<any>>();
  const skills = new Map<string, Skill>();
  const providers = new Map<string, Provider>();
  const hooks = new Hooks();
  const declaredAgents = agents.map((agent) => {
    (agent.tools ?? []).forEach((tool) => once(tools, "tool", tool));
    (agent.skills ?? []).forEach((skill) => once(skills, "skill", skill));
    providers.set(agent.model.provider.id, agent.model.provider);
    return declaredAgent(agent, hooks);
  });
  const sessionHooks = [...own, ...(options.hooks ?? [])].map((hook) => hooks.declare(hook));
  const params: Json = {
    id,
    root: options.root,
    config: options.config ?? null,
    resume: resumed(options),
    attended,
    agent_tool: agentTool(options),
    providers: [...providers.values()].map((provider) => ({
      declared: wire.declared(provider.definition),
      settings: Object.entries(provider.settings),
    })),
    agents: declaredAgents,
    tools: [...tools.values()].map((tool) => ({
      name: tool.name,
      description: tool.description,
      schema: tool.schema,
      read_only: tool.readOnly ?? false,
      preview: typeof tool.preview === "function",
    })),
    skills: [...skills.values()].map((skill) => ({
      name: skill.name,
      description: skill.description,
      instructions: skill.instructions,
      user_invocable: skill.userInvocable ?? true,
    })),
    hooks: sessionHooks,
  };
  return {
    numbering: hooks,
    hooks: hooks.kept,
    skills,
    tools,
    agents: new Map(agents.map((agent) => [agent.name, agent])),
    providers: [...providers.values()],
    params,
  };
}

function agentTool(options: SessionOptions): Json {
  const given = options.agentTool;
  if (given === undefined) return null;
  return {
    description: given.description ?? null,
    options: (given.options ?? []).map((option) => ({
      name: option.name,
      schema: option.schema,
      description: option.description,
      required: option.required ?? false,
    })),
  };
}

function resumed(options: SessionOptions): Json {
  const resume = options.resume;
  if (resume === undefined) return null;
  return {
    messages: resume.messages.map(wire.message),
    calls: (resume.calls ?? []) as unknown as Json,
    folders: resume.folders ?? [],
    metadata: resume.metadata ?? {},
  };
}
