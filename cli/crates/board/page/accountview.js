import { runsOn } from "./lastmodels.js";
import { inOrder } from "./providers.js";

const EVERY = [];

function serviceOf(found, name) {
  return (found.catalog || EVERY).find((each) => each.name === name) || null;
}

function drawn(found, who, fits) {
  const ai = inOrder(found.accounts || EVERY)
    .filter((each) => each.connected && who === "server")
    .map((each) => ({ key: `${who}:ai:${each.id}`, kind: "ai", who, id: each.id, name: each.label, account: each }));
  const tools = (found.tools || EVERY).filter(fits).map((each) => {
    const service = serviceOf(found, each.name);
    return { key: `${who}:tool:${each.name}`, kind: "tool", who, id: each.name, name: service?.label || each.name, tool: each, service };
  });
  return [...ai, ...tools];
}

export function rowsOf({ own, server }) {
  const mine = own ? drawn(own, "own", (each) => each.from === "own") : [];
  const shared = server ? drawn(server, "server", () => true) : own ? drawn(own, "server", (each) => each.from !== "own") : [];
  return [...mine, ...shared];
}

export function joined(rows) {
  const groups = new Map();
  for (const row of rows) {
    const key = `${row.kind}:${row.id}`;
    groups.set(key, [...(groups.get(key) || []), row]);
  }
  return [...groups.values()];
}

export function hubRow(now, owns) {
  if (!now?.connected && !now?.pending) return null;
  const own = now.connected ? now.from === "own" : true;
  return { key: "hub", kind: "hub", who: own && owns ? "own" : "server", id: "github", name: "GitHub", hub: now, service: null };
}

export function doingOf(row, rows, { manages, owns, may }) {
  const has = (who) => rows.some((each) => each.who === who && each.kind === row.kind && each.id === row.id);
  const known = row.kind !== "ai" && Boolean(row.service);
  return {
    off: row.who === "own" || manages,
    use: known && row.who === "server" && owns && may.tools && !has("own"),
    share: known && row.who === "own" && manages && !has("server"),
    again: row.kind === "ai" && Boolean(row.account.error) && manages,
  };
}

export function usersOf(row, cards, me) {
  if (row.kind !== "ai") return 0;
  return cards.filter((card) => (row.who === "server" || card.owner?.id === me) && runsOn(card, row.id, row.who)).length;
}

export const thinkers = (found) => inOrder(found.accounts || EVERY).filter((each) => !each.connected).map((each) => ({ kind: "ai", id: each.id, name: each.label }));

export function offersOf(found, who, { tools }, hub) {
  const held = (each) => each.connected !== false && (who === "server" || each.from === "own");
  const kept = new Set((found.tools || EVERY).filter(held).map((each) => each.name));
  const listed = (found.catalog || EVERY).filter((each) => !kept.has(each.name) && each.name !== "github").map((each) => ({ kind: "tool", id: each.name, name: each.label, service: each }));
  const service = serviceOf(found, "github");
  const lent = hub === undefined && service && !kept.has("github") ? [{ kind: "tool", id: "github", name: "GitHub", service }] : [];
  const github = hub ? [{ kind: "hub", id: "github", name: "GitHub", service: null }] : lent;
  return { tools: tools ? [...github, ...listed, { kind: "mcp", id: "mcp", name: "" }] : [] };
}

export function sought(offers, words) {
  const wanted = words.trim().toLowerCase();
  return offers.filter((each) => each.name.toLowerCase().includes(wanted));
}

export function lineFor(row, act) {
  if (row.kind === "ai") return act === "off" ? `/provider ${row.id} off` : `/provider ${row.id}`;
  return act === "off" ? `/tools remove ${row.id}` : `/tools add ${row.id}`;
}
