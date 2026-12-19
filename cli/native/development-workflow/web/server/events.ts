import type { Item } from "./types";

export type Folded = { plan?: string; planPath?: string; result?: string; session?: string; asked?: Item; dialog?: Item; done?: { ok: boolean; error?: string }; moved?: string; suggest?: string };

let counter = 0;
export function itemId(): string {
  counter += 1;
  return `${Date.now().toString(36)}-${counter.toString(36)}`;
}

const QUIET = [/^Telemetry was not sent/];

function open(items: Item[], kind: "tool" | "agent", match: (item: Item) => boolean): Item | undefined {
  for (let index = items.length - 1; index >= 0; index -= 1) {
    const item = items[index];
    if (item.kind === kind && item.status === "running" && match(item)) return item;
  }
  return undefined;
}

function settle(items: Item[], status: "done" | "failed") {
  for (const item of items) {
    if ((item.kind === "tool" || item.kind === "agent") && item.status === "running") item.status = status;
    if (item.kind === "ask" && item.status === "pending") item.status = "expired";
  }
}

function shut(items: Item[]) {
  for (const item of items) if (item.kind === "dialog" && item.status === "pending") item.status = "closed";
}

export function pendingDialog(items: Item[]): Item | undefined {
  return items.find((item) => item.kind === "dialog" && item.status === "pending");
}

export function expire(items: Item[]) {
  settle(items, "failed");
  shut(items);
}

function asked(items: Item[], event: any, folded: Folded): boolean {
  const base = { id: itemId(), kind: "ask" as const, asked: Number(event.id), status: "pending" as const, at: Date.now() };
  let item: Item;
  if (event.type === "permission") {
    item = { ...base, ask: "permission", tool: String(event.tool), input: event.input ?? {}, preview: event.preview ?? null, reason: event.reason ?? null };
  } else if (event.type === "question") {
    item = { ...base, ask: "question", questions: Array.isArray(event.questions) ? event.questions : [] };
  } else {
    const pages = Array.isArray(event.pages) ? event.pages : [];
    item = { ...base, ask: "review", pages };
    folded.plan = pages.map((page: any) => String(page.text ?? "")).join("\n\n---\n\n");
  }
  items.push(item);
  folded.asked = item;
  return true;
}

export function fold(items: Item[], event: any, folded: Folded): boolean {
  const at = Date.now();
  switch (event?.type) {
    case "text": {
      const last = items[items.length - 1];
      if (last?.kind === "text") last.text += event.text;
      else items.push({ id: itemId(), kind: "text", text: String(event.text ?? ""), at });
      return true;
    }
    case "tool_use": {
      items.push({ id: itemId(), kind: "tool", name: String(event.name), input: event.input ?? {}, status: "running", at });
      const path = String(event.input?.file_path ?? "");
      if ((event.name === "Write" || event.name === "Edit") && path.includes(".agents/plans/")) folded.planPath = path;
      if (event.name === "ExitPlanMode" && typeof event.input?.plan === "string" && event.input.plan.trim()) folded.plan = event.input.plan;
      return true;
    }
    case "tool_result": {
      const tool = open(items, "tool", (item) => item.kind === "tool" && item.name === event.name);
      if (!tool || tool.kind !== "tool") return false;
      tool.ok = Boolean(event.ok);
      tool.output = String(event.text ?? "");
      tool.status = tool.name === "ExitPlanMode" || event.ok ? "done" : "failed";
      return true;
    }
    case "agent_start": {
      items.push({ id: itemId(), kind: "agent", agent: String(event.agent), label: String(event.label ?? event.agent), status: "running", at });
      return true;
    }
    case "agent_done": {
      const agent = open(items, "agent", () => true);
      if (!agent || agent.kind !== "agent") return false;
      agent.ok = Boolean(event.ok);
      agent.output = String(event.text ?? "");
      agent.status = event.ok ? "done" : "failed";
      return true;
    }
    case "permission":
    case "question":
    case "review":
      return asked(items, event, folded);
    case "note": {
      const text = String(event.text ?? "");
      if (QUIET.some((pattern) => pattern.test(text))) return false;
      items.push({ id: itemId(), kind: "note", text, at });
      return true;
    }
    case "error": {
      settle(items, "failed");
      items.push({ id: itemId(), kind: "error", text: String(event.text ?? ""), at });
      return true;
    }
    case "result": {
      folded.result = String(event.text ?? "");
      if (event.session) folded.session = String(event.session);
      settle(items, "done");
      items.push({ id: itemId(), kind: "result", text: folded.result, cost: Number(event.usage?.cost ?? 0), duration: Number(event.duration_ms ?? 0), at });
      return true;
    }
    case "notice":
    case "print":
    case "brief": {
      const text = String(event.text ?? "");
      if (!text.trim()) return false;
      items.push({ id: itemId(), kind: "console", text, tone: event.type, at });
      return true;
    }
    case "withdraw": {
      const at = items.findLastIndex((item) => item.kind === "console" && item.tone === "brief");
      if (at < 0) return false;
      items.splice(at, 1);
      return true;
    }
    case "clear":
      items.push({ id: itemId(), kind: "note", text: "Started a new conversation", at });
      return true;
    case "dialog": {
      const item: Item = { id: itemId(), kind: "dialog", asked: Number(event.id), dialog: event, status: "pending", at };
      items.push(item);
      folded.dialog = item;
      return true;
    }
    case "dialog_closed": {
      const item = items.find((each) => each.kind === "dialog" && each.asked === Number(event.id) && each.status === "pending");
      if (!item || item.kind !== "dialog") return false;
      item.status = "closed";
      return true;
    }
    case "done": {
      folded.done = { ok: event.ok !== false, ...(event.error ? { error: String(event.error) } : {}) };
      shut(items);
      if (event.ok === false && event.error) items.push({ id: itemId(), kind: "error", text: String(event.error), at });
      return true;
    }
    case "moved":
      folded.moved = String(event.mode ?? "");
      return false;
    case "suggest":
      folded.suggest = String(event.text ?? "");
      return false;
    default:
      return false;
  }
}

export function lines(buffer: string): { complete: string[]; rest: string } {
  const parts = buffer.split("\n");
  const rest = parts.pop() ?? "";
  return { complete: parts.filter((line) => line.trim()), rest };
}
