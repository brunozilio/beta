import type { FileSink, Subprocess } from "bun";
import { expire, fold, itemId, lines, type Folded } from "./events";
import { place } from "./snippet";
import type { Store } from "./store";
import type { Card, Item, Mode } from "./types";

export type Turn = { prompt: string; mode: Mode; effort: string; model?: string };
export type Ended = Folded & { ok: boolean };

type Live = {
  child: Subprocess<"pipe", "pipe", "pipe">;
  input: FileSink;
  folded: Folded;
  waiting: ((ended: Ended) => void)[];
  idle: ReturnType<typeof setTimeout> | null;
  model: string;
  effort: string;
};

const IDLE_MS = 30 * 60 * 1000;

export class Runner {
  private live = new Map<string, Live>();
  onTurn: (card: Card, ended: Ended) => void | Promise<void> = () => {};
  onAsk: (card: Card, asked: Item) => boolean = () => false;

  constructor(private store: Store, private program: string) {}

  running(id: string): boolean {
    return this.store.get(id)?.state === "running";
  }

  alive(id: string): boolean {
    return this.live.has(id);
  }

  private write(live: Live, line: unknown) {
    live.input.write(`${JSON.stringify(line)}\n`);
    live.input.flush();
  }

  send(card: Card, turn: Turn): Promise<Ended> {
    let live = this.live.get(card.id);
    if (live && card.state !== "running" && (live.model !== (turn.model ?? "") || live.effort !== turn.effort)) {
      this.live.delete(card.id);
      if (live.idle) clearTimeout(live.idle);
      live.input.end();
      live.child.kill("SIGTERM");
      live = undefined;
    }
    if (card.state !== "running") card.startedAt = Date.now();
    card.state = "running";
    card.mode = turn.mode;
    this.store.put(card);
    if (live) {
      if (live.idle) clearTimeout(live.idle);
      live.folded = {};
      this.write(live, { type: "message", text: turn.prompt, mode: turn.mode });
      return new Promise((resolve) => live.waiting.push(resolve));
    }
    return this.spawn(card, turn);
  }

  answer(card: Card, asked: number, reply: Record<string, unknown>): boolean {
    const live = this.live.get(card.id);
    if (!live) return false;
    this.write(live, { ...reply, id: asked });
    return true;
  }

  interrupt(id: string): boolean {
    const live = this.live.get(id);
    if (!live) return false;
    this.write(live, { type: "interrupt" });
    setTimeout(() => {
      if (this.running(id) && this.live.get(id) === live) live.child.kill("SIGTERM");
    }, 8000);
    return true;
  }

  close(id: string) {
    const live = this.live.get(id);
    if (!live) return;
    live.input.end();
    setTimeout(() => this.live.get(id) === live && live.child.kill("SIGTERM"), 5000);
  }

  private spawn(card: Card, turn: Turn): Promise<Ended> {
    const args = [
      this.program,
      "-p",
      turn.prompt,
      "--output-format",
      "jsonl",
      "--input-format",
      "jsonl",
      "--permission-mode",
      turn.mode,
      "--effort",
      turn.effort,
      "--trust-workspace",
      ...(card.session ? ["--resume", card.session] : []),
      ...(turn.model ? ["--model", turn.model] : []),
    ];
    const child = Bun.spawn(args, { cwd: card.worktree, stdin: "pipe", stdout: "pipe", stderr: "pipe" });
    const live: Live = { child, input: child.stdin, folded: {}, waiting: [], idle: null, model: turn.model ?? "", effort: turn.effort };
    this.live.set(card.id, live);
    const first = new Promise<Ended>((resolve) => live.waiting.push(resolve));
    this.read(card, live);
    return first;
  }

  private ended(card: Card, live: Live, ok: boolean) {
    const ended = { ...live.folded, ok };
    if (ended.session) card.session = ended.session;
    const resolve = live.waiting.shift();
    card.state = live.waiting.length > 0 ? "running" : ok ? "idle" : "failed";
    this.store.put(card);
    resolve?.(ended);
    Promise.resolve(this.onTurn(card, ended)).catch(() => {});
    if (live.idle) clearTimeout(live.idle);
    live.idle = setTimeout(() => this.close(card.id), IDLE_MS);
  }

  private async read(card: Card, live: Live) {
    let buffer = "";
    let flushing: ReturnType<typeof setTimeout> | null = null;
    const publish = () => {
      if (flushing) return;
      flushing = setTimeout(() => {
        flushing = null;
        this.store.put(card);
      }, 80);
    };
    const decoder = new TextDecoder();
    for await (const chunk of live.child.stdout) {
      buffer += decoder.decode(chunk, { stream: true });
      const { complete, rest } = lines(buffer);
      buffer = rest;
      for (const line of complete) {
        let event: any;
        try {
          event = JSON.parse(line);
        } catch {
          continue;
        }
        if (!fold(card.items, event, live.folded)) continue;
        if (event.type === "tool_result") for (const item of card.items.slice(-6)) if (item.kind === "tool" && !item.place) place(item, card.worktree);
        if (event.type === "permission" || event.type === "question" || event.type === "review") {
          if (live.folded.asked && !this.onAsk(card, live.folded.asked)) card.state = "waiting";
          this.store.put(card);
        } else if (event.type === "result") {
          this.ended(card, live, true);
        } else if (event.type === "error") {
          this.ended(card, live, false);
        } else publish();
      }
    }
    const code = await live.child.exited;
    const err = (await new Response(live.child.stderr).text()).trim();
    if (flushing) clearTimeout(flushing);
    if (live.idle) clearTimeout(live.idle);
    if (this.live.get(card.id) !== live) return;
    this.live.delete(card.id);
    const unfinished = card.state === "running" || card.state === "waiting" || live.waiting.length > 0;
    if (unfinished) {
      const said = err || (code === 143 || code === 15 ? "stopped" : `the agent ended with status ${code}`);
      card.items.push({ id: itemId(), kind: "error", text: said.slice(-2000), at: Date.now() });
      expire(card.items);
      card.state = "failed";
      this.store.put(card);
      for (const resolve of live.waiting.splice(0)) resolve({ ...live.folded, ok: false });
    }
  }
}
