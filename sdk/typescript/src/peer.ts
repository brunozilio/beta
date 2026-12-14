import { BetaError, said } from "./errors";
import type { Json } from "./types";

export interface Asked {
  id: number;
  method: string;
  params: Json;
}

export interface Side {
  write(line: string): void;
  handle(asked: Asked): Promise<Json>;
  notified(method: string, params: Json): void;
}

interface Waiting {
  resolve(value: Json): void;
  reject(error: Error): void;
}

type Line = { id?: number; method?: string; params?: Json; result?: Json; error?: { message?: string; data?: Json } };

export class Peer {
  private next = 0;
  private waiting = new Map<number, Waiting>();
  private buffer = "";
  private decoder = new TextDecoder();
  private closed: string | null = null;

  constructor(private side: Side) {}

  request(method: string, params: Json, within?: number): Promise<Json> {
    if (this.closed !== null) return Promise.reject(new BetaError(this.closed));
    this.next += 1;
    const id = this.next;
    const line: Record<string, Json> = { id, method, params };
    if (within !== undefined) line.within = within;
    return new Promise((resolve, reject) => {
      this.waiting.set(id, { resolve, reject });
      this.send(line);
    });
  }

  notify(method: string, params: Json): void {
    if (this.closed === null) this.send({ method, params });
  }

  receive(bytes: Uint8Array): void {
    this.buffer += this.decoder.decode(bytes, { stream: true });
    let end = this.buffer.indexOf("\n");
    while (end >= 0) {
      const line = this.buffer.slice(0, end).trim();
      this.buffer = this.buffer.slice(end + 1);
      if (line.length > 0) this.route(line);
      end = this.buffer.indexOf("\n");
    }
  }

  close(reason: string): void {
    if (this.closed !== null) return;
    this.closed = reason;
    for (const waiting of this.waiting.values()) waiting.reject(new BetaError(reason));
    this.waiting.clear();
  }

  private send(line: Record<string, Json>): void {
    this.side.write(`${JSON.stringify(line)}\n`);
  }

  private route(text: string): void {
    let line: Line;
    try {
      line = JSON.parse(text) as Line;
    } catch {
      this.close("the engine wrote a line that is not JSON; it must write only protocol messages");
      return;
    }
    if (line.id !== undefined && line.method === undefined) return this.answered(line.id, line);
    if (line.method === undefined) return;
    if (line.id === undefined) return this.side.notified(line.method, line.params ?? null);
    void this.asked({ id: line.id, method: line.method, params: line.params ?? null });
  }

  private answered(id: number, line: Line): void {
    const waiting = this.waiting.get(id);
    if (waiting === undefined) return;
    this.waiting.delete(id);
    if (line.error !== undefined) {
      waiting.reject(new BetaError(line.error.message ?? "the engine failed without saying why", line.error.data));
    } else {
      waiting.resolve(line.result ?? null);
    }
  }

  private async asked(asked: Asked): Promise<void> {
    try {
      const result = await this.side.handle(asked);
      this.send({ id: asked.id, result: result ?? null });
    } catch (error) {
      const data = error instanceof BetaError && error.data !== undefined ? error.data : null;
      this.send({ id: asked.id, error: { message: said(error), data } });
    }
  }
}
