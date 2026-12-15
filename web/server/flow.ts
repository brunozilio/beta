import { existsSync, readFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import type { Config } from "./config";
import { itemId } from "./events";
import * as git from "./git";
import * as github from "./github";
import * as jira from "./jira";
import { describing, following, implementing, planning } from "./prompts";
import { commentsOf, allowedAlready, answered, pending, type Answered, type Ask } from "./asks";
import type { Ended, Runner } from "./runner";
import type { Store } from "./store";
import type { Card, Column, Item, Mode } from "./types";

function drafted(root: string, path?: string): string {
  if (!path) return "";
  const absolute = isAbsolute(path) ? path : join(root, path);
  return existsSync(absolute) ? readFileSync(absolute, "utf8") : "";
}

export function blank(fields: Partial<Card> & { title: string }): Card {
  const now = Date.now();
  return {
    id: crypto.randomUUID(),
    key: "",
    description: "",
    source: "local",
    link: "",
    issueType: "",
    jiraStatus: "",
    repo: "",
    column: "backlog",
    state: "idle",
    mode: "bypass",
    effort: "high",
    branch: "",
    worktree: "",
    base: "",
    plan: "",
    planState: "none",
    session: "",
    allowEdits: false,
    pull: null,
    items: [],
    added: 0,
    removed: 0,
    createdAt: now,
    updatedAt: now,
    ...fields,
  };
}

export class Flow {
  constructor(private config: Config, private store: Store, private runner: Runner) {
    runner.onAsk = (card, ask) => ask.kind === "ask" && this.asked(card, ask);
    runner.onTurn = (card, ended) => this.turned(card, ended).catch((error) => this.fail(card, error));
  }

  private note(card: Card, text: string) {
    card.items.push({ id: itemId(), kind: "note", text, at: Date.now() });
    this.store.put(card);
  }

  private fail(card: Card, error: unknown) {
    card.state = "failed";
    card.items.push({ id: itemId(), kind: "error", text: error instanceof Error ? error.message : String(error), at: Date.now() });
    this.store.put(card);
  }

  private background(card: Card, work: () => Promise<void>) {
    work().catch((error) => this.fail(card, error));
  }

  private async prepare(card: Card) {
    if (card.worktree) return;
    if (!card.repo) throw new Error("choose the repository this task changes before starting it");
    const key = card.key || `task-${card.id.slice(0, 6)}`;
    const made = await git.worktree(card.repo, key, card.title);
    card.worktree = made.path;
    card.branch = made.branch;
    card.base = made.base;
    this.note(card, `Worktree ${made.branch} from ${made.base}`);
  }

  private async tracker(card: Card, names: string[], text?: string) {
    if (card.source !== "jira" || !this.config.jira) return;
    try {
      if (text) await jira.comment(this.config.jira, card.key, text);
      const moved = await jira.transition(this.config.jira, card.key, names);
      if (moved) {
        card.jiraStatus = moved;
        this.store.put(card);
      }
    } catch (error) {
      this.note(card, error instanceof Error ? error.message : String(error));
    }
  }

  async measure(card: Card) {
    if (!card.worktree || !card.base) return;
    const counted = git.counted(await git.changes(card.worktree, card.base));
    card.added = counted.added;
    card.removed = counted.removed;
    this.store.put(card, false);
  }

  private turn(card: Card, prompt: string, mode: Mode) {
    return this.runner.send(card, { prompt, mode, effort: card.effort });
  }

  start(card: Card, feedback = "", said = true) {
    this.background(card, async () => {
      await this.prepare(card);
      card.column = "planning";
      card.planState = "none";
      card.mode = "plan";
      if (feedback && said) card.items.push({ id: itemId(), kind: "user", text: feedback, at: Date.now() });
      this.store.put(card);
      if (!feedback) this.tracker(card, ["In Progress", "Em andamento", "Doing"]);
      const prompt = feedback && card.session ? feedback : planning(card) + (feedback ? `\n\nThe person asked for changes to the previous plan:\n${feedback}` : "");
      await this.turn(card, prompt, "plan");
    });
  }

  asked(card: Card, ask: Ask): boolean {
    if (allowedAlready(card, ask)) {
      this.runner.answer(card, ask.asked, { type: "permission", allow: true });
      ask.status = "answered";
      ask.answer = "Allowed: all edits are allowed this session";
      return true;
    }
    if (ask.ask === "review" && ask.pages?.length) {
      card.plan = ask.pages.map((page) => page.text).join("\n\n---\n\n").trim();
      card.planState = "pending";
      card.column = "planning";
      card.items.push({ id: itemId(), kind: "plan", plan: card.plan, at: Date.now() });
    }
    return false;
  }

  answer(card: Card, asked: number, body: any) {
    const ask = pending(card, asked);
    if (!ask) throw new Error("that question was already answered or the agent stopped waiting for it");
    const given = answered(ask, body);
    if (!this.runner.answer(card, asked, given.reply)) {
      ask.status = "expired";
      this.store.put(card);
      throw new Error("the agent is no longer running; send a message to carry on");
    }
    ask.status = "answered";
    ask.answer = given.said;
    if (given.allowEdits) card.allowEdits = true;
    if (ask.ask === "review") this.reviewed(card, given);
    card.state = pending(card) ? "waiting" : "running";
    this.store.put(card);
    if (given.instead) this.say(card, given.instead, card.mode, card.effort);
  }

  private reviewed(card: Card, given: Answered) {
    const comments = given.comments ?? [];
    if (given.mode || comments.length) card.items.push({ id: itemId(), kind: "verdict", approved: Boolean(given.mode), said: given.said, comments, at: Date.now() });
    else card.items.push({ id: itemId(), kind: "user", text: given.said, at: Date.now() });
    if (!given.mode) {
      card.planState = "none";
      return;
    }
    card.planState = "accepted";
    card.mode = given.mode;
    card.column = "working";
  }

  accept(card: Card, choice: "auto" | "manual") {
    const review = pending(card);
    if (review?.ask === "review") return this.answer(card, review.asked, { verdict: choice === "auto" ? "bypass" : "manual" });
    if (card.planState !== "pending") throw new Error("there is no plan waiting for approval");
    card.planState = "accepted";
    card.mode = choice === "auto" ? "bypass" : "default";
    card.column = "working";
    card.items.push({ id: itemId(), kind: "verdict", approved: true, said: choice === "auto" ? "Yes, and use auto mode" : "Yes, and manually approve edits", comments: [], at: Date.now() });
    this.store.put(card);
    this.background(card, async () => {
      await this.turn(card, card.session ? implementing(card) : `${planning(card)}\n\n${implementing(card)}`, card.mode);
    });
  }

  change(card: Card, text: string, given: unknown = []) {
    const review = pending(card);
    if (review?.ask === "review") return this.answer(card, review.asked, { verdict: "change", text, comments: given });
    const comments = commentsOf(given);
    if (!comments.length) return this.start(card, text);
    card.items.push({ id: itemId(), kind: "verdict", approved: false, said: text || "Stayed in plan mode", comments, at: Date.now() });
    this.start(card, [...comments.map((comment) => `On "${comment.quote}": ${comment.text}`), text].filter(Boolean).join("\n\n"), false);
  }

  say(card: Card, text: string, mode: Mode, effort: string) {
    const item: Extract<Item, { kind: "user" }> = { id: itemId(), kind: "user", text, at: Date.now() };
    card.items.push(item);
    card.mode = mode;
    card.effort = effort;
    this.store.put(card);
    this.background(card, async () => {
      await this.prepare(card);
      item.checkpoint = await git.snapshot(card.worktree).catch(() => undefined);
      if (card.column === "backlog") card.column = mode === "plan" ? "planning" : "working";
      await this.turn(card, following(card, text), mode);
    });
  }

  private checkpointOf(card: Card, id: string): string {
    const item = card.items.find((each) => each.id === id);
    if (item?.kind !== "user" || !item.checkpoint) throw new Error("that message has no saved code to go back to");
    if (!card.worktree) throw new Error("this task has no worktree yet");
    return item.checkpoint;
  }

  async rewinding(card: Card, id: string) {
    return git.since(card.worktree, this.checkpointOf(card, id));
  }

  async rewind(card: Card, id: string) {
    const tree = this.checkpointOf(card, id);
    if (card.state === "running") throw new Error("stop the agent before rewinding its code");
    await git.rewind(card.worktree, tree);
    this.note(card, "Code rewind successful");
    await this.measure(card);
  }

  stop(card: Card): boolean {
    return this.runner.interrupt(card.id);
  }

  async turned(card: Card, ended: Ended) {
    await this.measure(card);
    if (!ended.ok || card.state === "running") return;
    if (card.column === "planning" && card.planState !== "pending") {
      const plan = (ended.plan || drafted(card.worktree, ended.planPath) || "").trim();
      if (plan && plan !== card.plan) {
        card.plan = plan;
        card.planState = "pending";
        card.state = "waiting";
        card.items.push({ id: itemId(), kind: "plan", plan, at: Date.now() });
        this.store.put(card);
      }
      return;
    }
    if (card.pull) return this.publish(card);
    if (card.column === "working" && card.planState === "accepted") await this.deliver(card, ended.result || "");
  }

  async deliver(card: Card, summary: string) {
    if (!card.worktree) throw new Error("this task has no worktree yet; start it first");
    if (await git.dirty(card.worktree)) {
      await git.commitAll(card.worktree, `feat: ${card.title.toLowerCase().slice(0, 60)}`);
    }
    if ((await git.ahead(card.worktree, card.base)) === 0) {
      this.note(card, "No commits on the branch, so no pull request was opened");
      return;
    }
    await git.push(card.worktree, card.branch);
    const title = card.key && card.source === "jira" ? `${card.key}: ${card.title}` : card.title;
    card.pull = await github.create(card.worktree, card.base, title, describing(card, summary));
    card.column = "review";
    this.note(card, `Pull request #${card.pull.number} opened`);
    await this.tracker(card, ["In Review", "Code Review", "Em revisão", "Review"], `Pull request opened by the agent: ${card.pull.url}`);
  }

  private async publish(card: Card) {
    if (!card.worktree) return;
    if (await git.dirty(card.worktree)) await git.commitAll(card.worktree, "fix: address review feedback");
    await git.push(card.worktree, card.branch);
    card.pull = (await github.view(card.worktree)) ?? card.pull;
    this.store.put(card);
  }

  move(card: Card, column: Column) {
    const before = card.column;
    card.column = column;
    this.store.put(card);
    if (before === "backlog" && column === "planning" && !this.runner.running(card.id)) this.start(card);
    if (column === "done" || column === "backlog") this.runner.close(card.id);
    if (column === "done" && before !== "done") this.background(card, () => this.tracker(card, ["Done", "Concluído", "Closed"]));
  }

  async refresh() {
    for (const card of this.store.all()) {
      if (!card.pull || card.column === "done" || !card.worktree) continue;
      const pull = await github.view(card.worktree, String(card.pull.number)).catch(() => null);
      if (!pull) continue;
      const changed = JSON.stringify(pull) !== JSON.stringify(card.pull);
      card.pull = pull;
      if (pull.state === "MERGED") {
        card.column = "done";
        this.note(card, `Pull request #${pull.number} merged`);
        await this.tracker(card, ["Done", "Concluído", "Closed"]);
        this.runner.close(card.id);
        await git.drop(card.repo, card.worktree);
      } else if (changed) {
        this.store.put(card);
      }
    }
  }

  async sync(): Promise<number> {
    if (!this.config.jira) throw new Error("Jira is not connected: run /tools add jira in beta, or set JIRA_URL, JIRA_USER and JIRA_TOKEN");
    const issues = await jira.search(this.config.jira, this.config.jql);
    let added = 0;
    for (const issue of issues) {
      const known = this.store.byKey(issue.key);
      if (known) {
        Object.assign(known, { title: issue.title, description: issue.description, jiraStatus: issue.status, link: issue.link || known.link });
        this.store.put(known, false);
        continue;
      }
      added += 1;
      this.store.put(
        blank({
          updatedAt: issue.updated,
          key: issue.key,
          title: issue.title,
          description: issue.description,
          source: "jira",
          link: issue.link,
          issueType: issue.type,
          jiraStatus: issue.status,
          createdAt: issue.updated,
        }),
        false,
      );
    }
    return added;
  }
}
