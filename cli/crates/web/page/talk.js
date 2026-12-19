const PAUSES = [500, 1000, 2000, 5000, 10000];

export function fresh() {
  return { items: [], asks: [], settings: {}, working: false, running: "" };
}

function grow(view, kind, text) {
  const last = view.items[view.items.length - 1];
  if (last?.kind === kind) last.text += text;
  else view.items.push({ kind, text });
}

function finished(view, event) {
  const open = view.items.findLast((each) => each.kind === "tool" && each.name === event.name && each.ok === undefined);
  const result = { ok: event.ok, result: event.text, diff: event.preview };
  if (open) Object.assign(open, result);
  else view.items.push({ kind: "tool", name: event.name, args: {}, ...result });
  view.running = "";
}

function agent(view, event) {
  if (event.type === "agent_start") {
    view.items.push({ kind: "agent", id: event.id, agent: event.agent, label: event.label, step: "", text: "", ended: "" });
    return;
  }
  const found = view.items.findLast((each) => each.kind === "agent" && each.id === event.id);
  if (!found) return;
  if (event.type === "agent_step") found.step = event.step;
  if (event.type === "agent_done") Object.assign(found, { ended: event.ended, text: event.text });
}

export function take(view, event) {
  switch (event.type) {
    case "snapshot": {
      const { settings } = view;
      Object.assign(view, fresh(), { settings });
      for (const each of event.events) take(view, each);
      break;
    }
    case "settings":
      view.settings = event;
      break;
    case "clear":
      Object.assign(view, { items: [], running: "" });
      break;
    case "prompt":
    case "print":
    case "note":
      if (event.text.trim()) view.items.push({ kind: event.type, text: event.text.trim() });
      break;
    case "text":
    case "thinking":
      grow(view, event.type, event.text);
      break;
    case "tool_call":
      view.items.push({ kind: "tool", name: event.name, args: event.args ?? {}, diff: event.preview });
      break;
    case "tool_result":
      finished(view, event);
      break;
    case "tasks":
      view.tasks = event.tasks;
      break;
    case "running":
      view.running = event.text;
      break;
    case "turn_start":
      view.working = true;
      break;
    case "turn_end":
      Object.assign(view, { working: false, running: "" });
      break;
    case "permission":
    case "question":
    case "review":
      if (!view.asks.some((each) => each.id === event.id)) view.asks.push(event);
      break;
    case "answered":
      view.asks = view.asks.filter((each) => each.id !== event.id);
      break;
    default:
      if (event.type.startsWith("agent_")) agent(view, event);
  }
  return view;
}

export class Talk {
  constructor(heard) {
    this.heard = heard;
    this.tries = 0;
    this.over = false;
  }

  connect() {
    const scheme = location.protocol === "https:" ? "wss" : "ws";
    const socket = new WebSocket(`${scheme}://${location.host}/api/live`);
    this.socket = socket;
    socket.addEventListener("message", (message) => {
      this.tries = 0;
      this.heard(JSON.parse(message.data));
    });
    socket.addEventListener("close", () => {
      if (this.over) return;
      this.heard({ type: "lost" });
      const pause = PAUSES[Math.min(this.tries, PAUSES.length - 1)];
      this.tries += 1;
      setTimeout(() => this.over || this.connect(), pause);
    });
  }

  send(message) {
    if (this.socket?.readyState !== WebSocket.OPEN) return false;
    this.socket.send(JSON.stringify(message));
    return true;
  }

  close() {
    this.over = true;
    this.socket?.close();
  }
}
