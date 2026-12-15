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
      return `Plan approved:\n${item.plan}`;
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
  "You work in a git worktree made for this task, on its own branch. Stay inside it. Nobody can answer a question during this run: decide what the task and the code leave open, and say each decision as an assumption.";

export function planning(card: Card, feedback = ""): string {
  return [
    task(card),
    "",
    WHERE,
    "Explore the code this task touches, then write a plan: what changes, in which files, how it is tested, the assumptions you made, and what stays out of scope. Write it to the plan file and present it with ExitPlanMode, in Markdown, with a level-one heading naming the change and a section named Files listing every file to change. The person reviews it after this run ends, so the panel closes without a verdict: that is expected. Then end with one short line saying the plan is ready for review, and nothing else.",
    feedback ? `\nThe person asked for changes to the previous plan:\n${feedback}\n\nPrevious conversation:\n${history(card)}` : "",
  ].join("\n");
}

export function implementing(card: Card): string {
  return [
    task(card),
    "",
    WHERE,
    `Implement this approved plan:\n\n${card.plan}`,
    "",
    "Follow the repository's own instructions and checks. Write or update the tests, run them and fix what fails. Commit the work in small Conventional Commits. Do not push and do not open a pull request: that happens after you finish. End with a short summary of what changed and how it was verified.",
  ].join("\n");
}

export function following(card: Card, text: string): string {
  return [
    task(card),
    "",
    WHERE,
    `Conversation so far:\n${history(card)}`,
    "",
    `The person now says:\n${text}`,
    "",
    "Commit any change you make in Conventional Commits. Do not push.",
  ].join("\n");
}

export function describing(card: Card, summary: string): string {
  const lines = [summary.trim()];
  if (card.plan) lines.push("", "<details><summary>Plan</summary>", "", card.plan, "", "</details>");
  if (card.link) lines.push("", `Task: ${card.link}`);
  return lines.join("\n");
}
