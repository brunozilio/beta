import type { Subprocess } from "bun";
import { fold, lines, itemId, type Folded } from "./events";
import type { Store } from "./store";
import type { Card, Mode } from "./types";

export type Run = { prompt: string; mode: Mode; effort: string; model?: string };

export class Runner {
  private live = new Map<string, Subprocess>();

  constructor(private store: Store, private program: string) {}

  running(id: string): boolean {
    return this.live.has(id);
  }

  stop(id: string): boolean {
    const child = this.live.get(id);
    if (!child) return false;
    child.kill("SIGTERM");
    setTimeout(() => this.live.has(id) && child.kill("SIGKILL"), 5000);
    return true;
  }

  async start(card: Card, asked: Run): Promise<Folded & { ok: boolean }> {
    if (this.live.has(card.id)) throw new Error("this task is already running; stop it first");
    const args = [
      this.program,
      "-p",
      asked.prompt,
      "--output-format",
      "jsonl",
      "--permission-mode",
      asked.mode,
      "--effort",
      asked.effort,
      "--trust-workspace",
      ...(asked.model ? ["--model", asked.model] : []),
    ];
    const child = Bun.spawn(args, { cwd: card.worktree, stdout: "pipe", stderr: "pipe", stdin: "ignore" });
    this.live.set(card.id, child);
    card.state = "running";
    this.store.put(card);
    const folded: Folded = {};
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
    for await (const chunk of child.stdout) {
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
        if (fold(card.items, event, folded)) publish();
      }
    }
    const code = await child.exited;
    const err = (await new Response(child.stderr).text()).trim();
    this.live.delete(card.id);
    if (flushing) clearTimeout(flushing);
    const ok = code === 0 && folded.result !== undefined;
    if (!ok) {
      const said = err || (code === 143 || code === null ? "stopped" : `the agent ended with status ${code}`);
      card.items.push({ id: itemId(), kind: "error", text: said.slice(-2000), at: Date.now() });
      for (const item of card.items) {
        if ((item.kind === "tool" || item.kind === "agent") && item.status === "running") item.status = "failed";
      }
    }
    card.state = ok ? "idle" : "failed";
    this.store.put(card);
    return { ...folded, ok };
  }
}
