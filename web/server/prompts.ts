import type { Project } from "./projects";
import type { Card, Item } from "./types";

export function about(project?: Project): string {
  if (!project) return "";
  const places = [
    project.jira ? `Jira space ${project.jira}` : "",
    project.confluence ? `Confluence space ${project.confluence}` : "",
    project.zephyr ? `Zephyr project ${project.zephyr}` : "",
  ].filter(Boolean);
  return [
    `Project: ${project.name}.${places.length ? ` Its work lives in the ${places.join(", the ")}; reach them through the connectors.` : ""}`,
    project.context.trim() ? `What the team keeps about this project:\n${project.context.trim()}` : "",
    "When you learn a lasting fact about the project that the next task will need (an AWS account or profile, an environment, a service address, a convention), write it on its own line as `remember: <fact>` in your final answer; the board saves it to the project. Never write a secret there.",
  ]
    .filter(Boolean)
    .join("\n\n");
}

function task(card: Card): string {
  const head = card.source === "jira" ? `Task ${card.key} (${card.issueType || "issue"}): ${card.title}` : `Task: ${card.title}`;
  return [head, card.description ? `\n${card.description}` : ""].join("\n");
}

function said(item: Item): string {
  switch (item.kind) {
    case "user":
      return `Person: ${item.text}`;
    case "result":
      return `You: ${item.text}`;
    case "plan":
      return `Plan:\n${item.plan}`;
    default:
      return "";
  }
}

export function history(card: Card, limit = 12000): string {
  const told = card.items.map(said).filter(Boolean);
  let text = "";
  for (let index = told.length - 1; index >= 0; index -= 1) {
    if (text.length + told[index].length > limit) break;
    text = `${told[index]}\n\n${text}`;
  }
  return text.trim();
}

const ASK =
  "The person follows this session on a board and answers your approvals and questions there: when the task leaves open a decision only they can make, ask with AskUserQuestion instead of guessing.";

const WHERE = `You work in a folder made for this task that holds one git worktree per repository of the project, each on the task's own branch. Stay inside it and change only the repositories the task needs. ${ASK}`;

const LOOSE = `This task belongs to no project and has no repository: you work in an empty folder made for it. Keep any file you produce there. ${ASK}`;

const FINISH =
  "Follow the repository's own instructions and checks. Write or update the tests, run them and fix what fails. Commit the work in small Conventional Commits. Do not push and do not open a pull request: the board does that when you finish. End with a short summary of what changed and how it was verified.";

const DONE = "End with a short summary of what you did and what the person should check.";

function where(project?: Project): string {
  return project ? WHERE : LOOSE;
}

function finish(project?: Project): string {
  return project ? FINISH : DONE;
}

export function planning(card: Card, project?: Project): string {
  return [
    task(card),
    "",
    about(project),
    "",
    where(project),
    project
      ? "Explore the code this task touches, then write a plan: what changes, in which files, how it is tested, the assumptions you made, and what stays out of scope. Write it to the plan file and present it with ExitPlanMode, in Markdown, with a level-one heading naming the change and a section named Files listing every file to change. If the person asks for changes, revise the plan and present it again."
      : "Research what the task needs, then write a plan: the steps, what each produces, the assumptions you made, and what stays out of scope. Write it to the plan file and present it with ExitPlanMode, in Markdown, with a level-one heading naming the work. If the person asks for changes, revise the plan and present it again.",
    "",
    `Once the plan is approved, carry it out. ${finish(project)}`,
  ].join("\n");
}

export function implementing(card: Card, project?: Project): string {
  return [`The plan is approved:\n\n${card.plan}`, "", `Carry it out. ${finish(project)}`].join("\n");
}

export function following(card: Card, text: string, project?: Project): string {
  if (card.session) return text;
  return [
    task(card),
    "",
    about(project),
    "",
    where(project),
    `Conversation so far:\n${history(card)}`,
    "",
    `The person now says:\n${text}`,
    ...(project ? ["", "Commit any change you make in Conventional Commits. Do not push."] : []),
  ].join("\n");
}

export function describing(card: Card, summary: string): string {
  const lines = [summary.trim()];
  if (card.plan) lines.push("", "<details><summary>Plan</summary>", "", card.plan, "", "</details>");
  if (card.link) lines.push("", `Task: ${card.link}`);
  return lines.join("\n");
}
