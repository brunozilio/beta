import { existsSync, readFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import type { Config } from "./config";
import { itemId } from "./events";
import * as git from "./git";
import { kept, remembered, repositoriesOf, type Projects } from "./projects";
import * as tasks from "./tasks";
import * as github from "./github";
import * as jira from "./jira";
import { describing, following, implementing, planning } from "./prompts";
import { commentsOf, allowedAlready, answered, pending, type Answered, type Ask } from "./asks";
import type { Ended, Runner } from "./runner";
import type { Store } from "./store";
import type { Card, Column, Item, Mode } from "./types";

export function modeFor(column: Column): Mode {
  if (column === "working") return "accept_edits";
  if (column === "review" || column === "done") return "default";
  return "plan";
}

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
    project: "",
    column: "backlog",
    state: "idle",
    mode: "plan",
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
  constructor(private config: Config, private store: Store, private runner: Runner, private projects: Projects) {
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
    const project = card.project ? this.projects.get(card.project) : undefined;
    if (card.project && !project) throw new Error("this task's project was deleted; create the task again");
    const repos = project ? repositoriesOf(project) : [];
    if (project && !repos.length) throw new Error(`${project.name} has no git repository yet: add a folder that holds one in Projects`);
    await tasks.open(card, repos, this.config.data);
    const names = tasks.treesOf(card).map((tree) => tree.name);
    this.note(card, names.length ? `Branch ${card.branch} from ${card.base} in ${names.join(", ")}` : "Working in a folder of its own, with no repository");
  }

  private remember(card: Card, text: string) {
    const project = this.projects.get(card.project);
    const facts = remembered(text);
    if (!project || !facts.length) return;
    const saved = kept(project.context, facts);
    if (!saved.added.length) return;
    this.projects.put({ ...project, context: saved.context, updatedAt: Date.now() });
    this.note(card, `Saved to ${project.name}'s memory: ${saved.added.join("; ")}`);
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
    const counted = git.counted(await tasks.changes(card));
    card.added = counted.added;
    card.removed = counted.removed;
    this.store.put(card, false);
  }

  private turn(card: Card, prompt: string) {
    card.mode = modeFor(card.column);
    return this.runner.send(card, { prompt, mode: card.mode, effort: card.effort, model: card.model || undefined });
  }

  start(card: Card, feedback = "", said = true) {
    this.background(card, async () => {
      await this.prepare(card);
      card.column = "planning";
      card.planState = "none";
      if (feedback && said) card.items.push({ id: itemId(), kind: "user", text: feedback, at: Date.now() });
      this.store.put(card);
      if (!feedback) this.tracker(card, ["In Progress", "Em andamento", "Doing"]);
      const prompt = feedback && card.session ? feedback : planning(card, this.projects.get(card.project)) + (feedback ? `\n\nThe person asked for changes to the previous plan:\n${feedback}` : "");
      await this.turn(card, prompt);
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
    if (given.instead) this.say(card, given.instead, card.effort);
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
    card.column = "working";
    card.mode = modeFor(card.column);
  }

  accept(card: Card) {
    const review = pending(card);
    if (review?.ask === "review") return this.answer(card, review.asked, { verdict: "accept" });
    if (card.planState !== "pending") throw new Error("there is no plan waiting for approval");
    card.planState = "accepted";
    card.column = "working";
    card.items.push({ id: itemId(), kind: "verdict", approved: true, said: "Approved", comments: [], at: Date.now() });
    this.store.put(card);
    this.background(card, async () => {
      await this.turn(card, card.session ? implementing(card, this.projects.get(card.project)) : `${planning(card, this.projects.get(card.project))}\n\n${implementing(card, this.projects.get(card.project))}`);
    });
  }

  dismiss(card: Card) {
    const review = pending(card);
    if (review?.ask === "review") return this.answer(card, review.asked, { verdict: "dismiss" });
    if (card.planState !== "pending") throw new Error("there is no plan waiting for approval");
    card.planState = "none";
    card.items.push({ id: itemId(), kind: "user", text: "Dismissed", at: Date.now() });
    this.store.put(card);
  }

  change(card: Card, text: string, given: unknown = []) {
    const review = pending(card);
    if (review?.ask === "review") return this.answer(card, review.asked, { verdict: "change", text, comments: given });
    const comments = commentsOf(given);
    if (!comments.length) return this.start(card, text);
    card.items.push({ id: itemId(), kind: "verdict", approved: false, said: text || "Stayed in plan mode", comments, at: Date.now() });
    this.start(card, [...comments.map((comment) => `On "${comment.quote}": ${comment.text}`), text].filter(Boolean).join("\n\n"), false);
  }

  say(card: Card, text: string, effort: string) {
    const item: Extract<Item, { kind: "user" }> = { id: itemId(), kind: "user", text, at: Date.now() };
    card.items.push(item);
    card.effort = effort;
    this.store.put(card);
    this.background(card, async () => {
      await this.prepare(card);
      item.checkpoint = await tasks.snapshot(card).catch(() => undefined);
      if (commanded(text)) {
        await this.turn(card, text);
        return;
      }
      if (card.column === "backlog") card.column = "planning";
      await this.turn(card, following(card, text, this.projects.get(card.project)));
    });
  }

  private checkpointOf(card: Card, id: string): string {
    const item = card.items.find((each) => each.id === id);
    if (item?.kind !== "user" || !item.checkpoint) throw new Error("that message has no saved code to go back to");
    if (!card.worktree) throw new Error("this task has no worktree yet");
    return item.checkpoint;
  }

  async rewinding(card: Card, id: string) {
    return tasks.since(card, this.checkpointOf(card, id));
  }

  async rewind(card: Card, id: string) {
    const tree = this.checkpointOf(card, id);
    if (card.state === "running") throw new Error("stop the agent before rewinding its code");
    await tasks.rewind(card, tree);
    this.note(card, "Code rewind successful");
    await this.measure(card);
  }

  stop(card: Card): boolean {
    return this.runner.interrupt(card.id);
  }

  async turned(card: Card, ended: Ended) {
    await this.measure(card);
    if (commanded(ended.line ?? "") && !ended.result) return;
    if (ended.result) this.remember(card, ended.result);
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
    if (!tasks.treesOf(card).length) {
      card.column = "review";
      this.note(card, "Finished. With no repository there is no pull request: check the result and move it to Done");
      this.store.put(card);
      return;
    }
    const title = card.key && card.source === "jira" ? `${card.key}: ${card.title}` : card.title;
    const opened: string[] = [];
    for (const tree of tasks.treesOf(card)) {
      if (await git.dirty(tree.path)) await git.commitAll(tree.path, `feat: ${card.title.toLowerCase().slice(0, 60)}`);
      if ((await git.ahead(tree.path, tree.base)) === 0) continue;
      await git.push(tree.path, tree.branch);
      tree.pull = await github.create(tree.path, tree.base, title, describing(card, summary));
      opened.push(tree.pull.url);
      card.pull ??= tree.pull;
      this.note(card, `Pull request #${tree.pull.number} opened${tree.name ? ` in ${tree.name}` : ""}`);
    }
    if (!opened.length) {
      this.note(card, "No commits on the branch, so no pull request was opened");
      return;
    }
    card.column = "review";
    this.store.put(card);
    await this.tracker(card, ["In Review", "Code Review", "Em revisão", "Review"], `Pull request opened by the agent: ${opened.join(" ")}`);
  }

  private async publish(card: Card) {
    for (const tree of tasks.treesOf(card)) {
      if (!tree.pull) continue;
      if (await git.dirty(tree.path)) await git.commitAll(tree.path, "fix: address review feedback");
      await git.push(tree.path, tree.branch);
      tree.pull = (await github.view(tree.path)) ?? tree.pull;
    }
    card.pull = tasks.treesOf(card).find((tree) => tree.pull)?.pull ?? card.pull;
    this.store.put(card);
  }

  move(card: Card, column: Column) {
    const before = card.column;
    card.column = column;
    card.mode = modeFor(column);
    this.store.put(card);
    if (before === "backlog" && column === "planning" && !this.runner.running(card.id)) this.start(card);
    if (column === "done" || column === "backlog") this.runner.close(card.id);
    if (column === "done" && before !== "done") this.background(card, () => this.tracker(card, ["Done", "Concluído", "Closed"]));
  }

  async refresh() {
    for (const card of this.store.all()) {
      if (!card.pull || card.column === "done" || !card.worktree) continue;
      let changed = false;
      const trees = tasks.treesOf(card).filter((tree) => tree.pull);
      for (const tree of trees) {
        const pull = await github.view(tree.path, String(tree.pull!.number)).catch(() => null);
        if (!pull) continue;
        if (JSON.stringify(pull) !== JSON.stringify(tree.pull)) changed = true;
        if (pull.state === "MERGED" && tree.pull!.state !== "MERGED") this.note(card, `Pull request #${pull.number} merged${tree.name ? ` in ${tree.name}` : ""}`);
        tree.pull = pull;
      }
      card.pull = trees[0]?.pull ?? card.pull;
      if (trees.length && trees.every((tree) => tree.pull!.state === "MERGED")) {
        card.column = "done";
        this.store.put(card);
        await this.tracker(card, ["Done", "Concluído", "Closed"]);
        this.runner.close(card.id);
        await tasks.drop(card);
      } else if (changed) {
        this.store.put(card);
      }
    }
  }

  async sync(): Promise<number> {
    if (!this.config.jira) throw new Error(`Jira is not connected: run /tools add atlassian in ${this.config.name}, or set JIRA_URL, JIRA_USER and JIRA_TOKEN`);
    const spaces = new Map(this.projects.all().filter((project) => project.jira).map((project) => [project.jira, project.id]));
    const space = (key: string) => spaces.get(key.split("-")[0]) ?? "";
    let added = 0;
    for (const issue of await jira.search(this.config.jira, this.config.jql)) {
      const known = this.store.byKey(issue.key);
      if (known) {
        Object.assign(known, { title: issue.title, description: issue.description, jiraStatus: issue.status, link: issue.link || known.link });
        if (!known.worktree) known.project ||= space(issue.key);
        this.store.put(known, false);
        continue;
      }
      added += 1;
      this.store.put(
        blank({
          project: space(issue.key),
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

export function commanded(text: string): boolean {
  return /^[/!]/.test(text.trim());
}
