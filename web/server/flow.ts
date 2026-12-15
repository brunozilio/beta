import { existsSync, readFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import type { Config } from "./config";
import { itemId } from "./events";
import * as git from "./git";
import * as github from "./github";
import * as jira from "./jira";
import { describing, following, implementing, planning } from "./prompts";
import type { Runner } from "./runner";
import type { Store } from "./store";
import type { Card, Column, Mode } from "./types";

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
  constructor(private config: Config, private store: Store, private runner: Runner) {}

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

  start(card: Card, feedback = "") {
    this.background(card, async () => {
      await this.prepare(card);
      card.column = "planning";
      card.planState = "none";
      card.mode = "plan";
      if (feedback) card.items.push({ id: itemId(), kind: "user", text: feedback, at: Date.now() });
      this.store.put(card);
      if (!feedback) this.tracker(card, ["In Progress", "Em andamento", "Doing"]);
      const ran = await this.runner.start(card, { prompt: planning(card, feedback), mode: "plan", effort: card.effort });
      if (!ran.ok) return;
      card.plan = (ran.plan || drafted(card.worktree, ran.planPath) || ran.result || "").trim();
      card.planState = card.plan ? "pending" : "none";
      card.state = card.plan ? "waiting" : "idle";
      if (card.plan) card.items.push({ id: itemId(), kind: "plan", plan: card.plan, at: Date.now() });
      this.store.put(card);
    });
  }

  accept(card: Card, choice: "auto" | "manual") {
    if (card.planState !== "pending") throw new Error("there is no plan waiting for approval");
    card.planState = "accepted";
    card.mode = choice === "auto" ? "bypass" : "accept_edits";
    card.column = "working";
    card.items.push({
      id: itemId(),
      kind: "user",
      text: choice === "auto" ? "Yes, and use auto mode" : "Yes, and only accept edits",
      at: Date.now(),
    });
    this.store.put(card);
    this.background(card, async () => {
      const ran = await this.runner.start(card, { prompt: implementing(card), mode: card.mode, effort: card.effort });
      await this.measure(card);
      if (ran.ok) await this.deliver(card, ran.result || "");
    });
  }

  say(card: Card, text: string, mode: Mode, effort: string) {
    card.items.push({ id: itemId(), kind: "user", text, at: Date.now() });
    card.mode = mode;
    card.effort = effort;
    this.store.put(card);
    this.background(card, async () => {
      await this.prepare(card);
      if (card.column === "backlog") card.column = mode === "plan" ? "planning" : "working";
      const ran = await this.runner.start(card, { prompt: following(card, text), mode, effort });
      const plan = ran.plan || drafted(card.worktree, ran.planPath);
      if (plan && mode === "plan") {
        card.plan = plan.trim();
        card.planState = "pending";
        card.state = "waiting";
        card.column = "planning";
        card.items.push({ id: itemId(), kind: "plan", plan: card.plan, at: Date.now() });
        this.store.put(card);
      }
      await this.measure(card);
      if (ran.ok && card.pull) await this.publish(card);
    });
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
