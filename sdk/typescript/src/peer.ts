import { EngineError, said } from "./errors";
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
  failure?: new (message: string, data?: Json) => EngineError;
}

interface Waiting {
  resolve(value: Json): void;
  reject(error: Error): void;
}

export const LINE_LIMIT = 256 * 1024 * 1024;

type Line = { id?: number; method?: string; params?: Json; result?: Json; error?: { message?: string; data?: Json } };

export class Peer {
  private next = 0;
  private waiting = new Map<number, Waiting>();
  private buffer = "";
  private decoder = new TextDecoder();
  private closed: string | null = null;
  private emptied: (() => void)[] = [];

  private failure: new (
    message: string,
    data?: Json,
  ) => EngineError;

  constructor(
    private side: Side,
    private limit = LINE_LIMIT,
  ) {
    this.failure = side.failure ?? EngineError;
  }

  request(method: string, params: Json, within?: number): Promise<Json> {
    if (this.closed !== null) return Promise.reject(new this.failure(this.closed));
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

  answeredAll(): Promise<void> {
    if (this.waiting.size === 0) return Promise.resolve();
    return new Promise((resolve) => this.emptied.push(resolve));
  }

  receive(bytes: Uint8Array): void {
    if (this.closed !== null) return;
    const seen = this.buffer.length;
    this.buffer += this.decoder.decode(bytes, { stream: true });
    let start = 0;
    let end = this.buffer.indexOf("\n", seen);
    while (end >= 0 && this.closed === null) {
      const line = this.buffer.slice(start, end).trim();
      start = end + 1;
      if (line.length > 0) this.route(line);
      end = this.buffer.indexOf("\n", start);
    }
    this.buffer = this.closed === null ? this.buffer.slice(start) : "";
    if (this.buffer.length > this.limit) {
      this.buffer = "";
      this.close("the engine sent a message longer than the limit; it was stopped, so create the engine again");
    }
  }

  close(reason: string): void {
    if (this.closed !== null) return;
    this.closed = reason;
    for (const waiting of this.waiting.values()) waiting.reject(new this.failure(reason));
    this.waiting.clear();
    this.rested();
  }

  private rested(): void {
    if (this.waiting.size > 0) return;
    for (const resolve of this.emptied.splice(0)) resolve();
  }

  private send(line: Record<string, Json>): void {
    this.side.write(`${JSON.stringify(line)}\n`);
  }

  private route(text: string): void {
    let parsed: unknown;
    try {
      parsed = JSON.parse(text);
    } catch {
      this.close("the engine wrote a line that is not JSON; it must write only protocol messages");
      return;
    }
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) return;
    const line = parsed as Line;
    if (typeof line.id === "number" && line.method === undefined) return this.answered(line.id, line);
    if (typeof line.method !== "string") return;
    if (line.id !== undefined && typeof line.id !== "number") return;
    if (line.id === undefined) return this.side.notified(line.method, line.params ?? null);
    void this.asked({ id: line.id, method: line.method, params: line.params ?? null });
  }

  private answered(id: number, line: Line): void {
    const waiting = this.waiting.get(id);
    if (waiting === undefined) return;
    this.waiting.delete(id);
    if (line.error !== undefined && line.error !== null) {
      const message = typeof line.error.message === "string" ? line.error.message : "the engine failed without saying why";
      waiting.reject(new this.failure(message, line.error.data));
    } else {
      waiting.resolve(line.result ?? null);
    }
    this.rested();
  }

  private async asked(asked: Asked): Promise<void> {
    try {
      const result = await this.side.handle(asked);
      this.send({ id: asked.id, result: result ?? null });
    } catch (error) {
      const data = error instanceof EngineError && error.data !== undefined ? error.data : null;
      this.send({ id: asked.id, error: { message: said(error), data } });
    }
  }
}
