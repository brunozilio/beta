import { mkdirSync, existsSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expire } from "./events";
import type { Card } from "./types";

export class Store {
  private cards = new Map<string, Card>();
  private file: string;
  private pending: ReturnType<typeof setTimeout> | null = null;
  private listeners = new Set<(card: Card | { id: string; gone: true }) => void>();

  constructor(folder: string) {
    mkdirSync(folder, { recursive: true, mode: 0o700 });
    this.file = join(folder, "cards.json");
    if (existsSync(this.file)) {
      const saved: Card[] = JSON.parse(readFileSync(this.file, "utf8"));
      for (const card of saved) {
        if (card.state === "running") card.state = "failed";
        if (card.state === "waiting" && card.planState !== "pending") card.state = "idle";
        expire(card.items);
        card.session ??= "";
        card.allowEdits ??= false;
        this.cards.set(card.id, card);
      }
    }
  }

  all(): Card[] {
    return [...this.cards.values()].sort((a, b) => b.updatedAt - a.updatedAt);
  }

  get(id: string): Card | undefined {
    return this.cards.get(id);
  }

  byKey(key: string): Card | undefined {
    return [...this.cards.values()].find((card) => card.key === key);
  }

  put(card: Card, touch = true): Card {
    if (touch) card.updatedAt = Date.now();
    this.cards.set(card.id, card);
    this.save();
    for (const listener of this.listeners) listener(card);
    return card;
  }

  remove(id: string) {
    this.cards.delete(id);
    this.save();
    for (const listener of this.listeners) listener({ id, gone: true });
  }

  listen(listener: (card: Card | { id: string; gone: true }) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private save() {
    if (this.pending) return;
    this.pending = setTimeout(() => {
      this.pending = null;
      const temporary = `${this.file}.new`;
      writeFileSync(temporary, JSON.stringify(this.all()), { mode: 0o600 });
      renameSync(temporary, this.file);
    }, 150);
  }
}
