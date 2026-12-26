import { t } from "./words.js";

export const titleOf = (ask) => t("{} wants to connect {}", ask.name || ask.who, ask.label);

export function asksIn(allowed, may) {
  if (!may?.manage) return [];
  return (allowed?.asks || []).map((ask) => ({ kind: "tool", key: `tool:${ask.at}:${ask.tool}`, at: ask.at, tool: ask, card: { id: "", title: titleOf(ask), updatedAt: ask.at, items: [] } }));
}

export function mineOf(allowed, own) {
  const held = new Set((own?.tools || []).filter((each) => each.from === "own").map((each) => each.name));
  const latest = new Map();
  for (const ask of allowed?.asks || []) if (!(latest.get(ask.tool)?.at > ask.at)) latest.set(ask.tool, ask);
  return [...latest.values()].filter((ask) => !(ask.state === "approved" && held.has(ask.tool)));
}

export function approved(allowed, tool) {
  return (allowed?.asks || []).some((ask) => ask.tool === tool && ask.state === "approved");
}
