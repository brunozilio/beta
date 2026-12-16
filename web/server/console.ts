import { join } from "node:path";
import type { Config } from "./config";
import { itemId } from "./events";
import { blank } from "./flow";
import { Runner, type Mentions, type Menu } from "./runner";
import { Store } from "./store";
import type { Card } from "./types";

const ID = "00000000-0000-4000-8000-000000000000";
const KEPT = 400;

export class Console {
  readonly store: Store;
  readonly runner: Runner;
  menu: Menu = { entries: [], arguments: {} };
  mentions: Mentions = { agents: [], skills: [] };
  private told = new Set<(data: unknown) => void>();

  constructor(private config: Config) {
    this.store = new Store(join(config.data, "console"));
    this.runner = new Runner(this.store, config.program);
    this.runner.onMenu = (menu) => {
      this.menu = menu;
      this.tell({ menu });
    };
    this.runner.onMentions = (mentions) => {
      this.mentions = mentions;
      this.tell({ mentions });
    };
    this.store.listen((card) => "items" in card && this.tell({ console: card }));
  }

  card(): Card {
    const found = this.store.get(ID);
    if (found) {
      found.worktree = this.config.workspace;
      return found;
    }
    return this.store.put(blank({ id: ID, title: "Console", mode: "default", effort: this.config.effort, worktree: this.config.workspace }));
  }

  start() {
    const card = this.card();
    card.session = "";
    this.runner.open(card, { mode: "default", effort: card.effort });
  }

  run(text: string) {
    const card = this.card();
    card.items.push({ id: itemId(), kind: "user", text, at: Date.now() });
    if (card.items.length > KEPT) card.items.splice(0, card.items.length - KEPT);
    this.store.put(card);
    return this.runner.send(card, { prompt: text, mode: "default", effort: card.effort });
  }

  reply(asked: number, body: { value?: unknown; closed?: boolean }): boolean {
    return this.runner.dialog(this.card(), asked, body);
  }

  forget() {
    const card = this.card();
    card.items = [];
    this.store.put(card);
  }

  listen(listener: (data: unknown) => void): () => void {
    this.told.add(listener);
    return () => this.told.delete(listener);
  }

  private tell(data: unknown) {
    for (const listener of this.told) listener(data);
  }
}
