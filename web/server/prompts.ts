import type { Card, Item } from "./types";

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

const WHERE =
  "You work in a git worktree made for this task, on its own branch. Stay inside it. The person follows this session on a board and answers your approvals and questions there: when the task leaves open a decision only they can make, ask with AskUserQuestion instead of guessing.";

const FINISH =
  "Follow the repository's own instructions and checks. Write or update the tests, run them and fix what fails. Commit the work in small Conventional Commits. Do not push and do not open a pull request: the board does that when you finish. End with a short summary of what changed and how it was verified.";

export function planning(card: Card): string {
  return [
    task(card),
    "",
    WHERE,
    "Explore the code this task touches, then write a plan: what changes, in which files, how it is tested, the assumptions you made, and what stays out of scope. Write it to the plan file and present it with ExitPlanMode, in Markdown, with a level-one heading naming the change and a section named Files listing every file to change. If the person asks for changes, revise the plan and present it again.",
    "",
    `Once the plan is approved, implement it. ${FINISH}`,
  ].join("\n");
}

export function implementing(card: Card): string {
  return [`The plan is approved:\n\n${card.plan}`, "", `Implement it. ${FINISH}`].join("\n");
}

export function following(card: Card, text: string): string {
  if (card.session) return text;
  return [task(card), "", WHERE, `Conversation so far:\n${history(card)}`, "", `The person now says:\n${text}`, "", "Commit any change you make in Conventional Commits. Do not push."].join("\n");
}

export function describing(card: Card, summary: string): string {
  const lines = [summary.trim()];
  if (card.plan) lines.push("", "<details><summary>Plan</summary>", "", card.plan, "", "</details>");
  if (card.link) lines.push("", `Task: ${card.link}`);
  return lines.join("\n");
}
