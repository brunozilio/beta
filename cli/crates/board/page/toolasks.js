import { t } from "./words.js";

export const titleOf = (ask) => t("{} wants to connect {}", ask.name || ask.who, ask.label);

export function asksIn(allowed, may) {
  if (!may?.manage) return [];
  return (allowed?.asks || []).map((ask) => ({ kind: "tool", key: `tool:${ask.key}`, at: ask.at, tool: ask, card: { id: "", title: titleOf(ask), updatedAt: ask.at, items: [] } }));
}

const bare = (url) => String(url || "").replace(/^https?:\/\//, "").replace(/[?#].*$/, "").replace(/\/+$/, "");

function connected(ask, own) {
  const held = (own?.tools || []).find((each) => each.from === "own" && each.name === ask.tool);
  return Boolean(held) && (!ask.url || bare(ask.url) === bare(held.address));
}

export function mineOf(allowed, own) {
  const latest = new Map();
  for (const ask of allowed?.asks || []) if (!(latest.get(ask.tool)?.at > ask.at)) latest.set(ask.tool, ask);
  return [...latest.values()].filter((ask) => !(ask.state === "approved" && connected(ask, own)));
}

export function onlyReads(allowed, tool) {
  const all = (allowed?.asks || []).filter((ask) => ask.tool === tool);
  const given = all.find((ask) => ask.state === "approved");
  return given && !given.changes && !all.some((ask) => ask.state === "waiting") ? given : null;
}

export function approved(allowed, tool) {
  return (allowed?.asks || []).some((ask) => ask.tool === tool && ask.state === "approved");
}
