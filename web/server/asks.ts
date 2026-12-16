import type { Card, Item, Mode } from "./types";

export type Ask = Extract<Item, { kind: "ask" }>;
export type Reply = { type: string; [key: string]: unknown };
export type Comment = { quote: string; text: string };
export type Answered = { reply: Reply; said: string; mode?: Mode; allowEdits?: boolean; instead?: string; comments?: Comment[] };

const EDITS = new Set(["Edit", "Write", "NotebookEdit", "MultiEdit"]);

export function pending(card: Card, asked?: number): Ask | undefined {
  for (let index = card.items.length - 1; index >= 0; index -= 1) {
    const item = card.items[index];
    if (item.kind === "ask" && item.status === "pending" && (asked === undefined || item.asked === asked)) return item;
  }
  return undefined;
}

export function allowedAlready(card: Card, ask: Ask): boolean {
  return ask.ask === "permission" && (card.allowEdits || card.column === "working") && EDITS.has(ask.tool ?? "");
}

function permission(ask: Ask, body: any): Answered {
  const choice = String(body.choice ?? "");
  if (choice === "yes") return { reply: { type: "permission", allow: true }, said: "Yes" };
  if (choice === "always") {
    const edits = EDITS.has(ask.tool ?? "");
    return { reply: { type: "permission", allow: true }, said: edits ? "Yes, allow all edits this session" : "Yes", allowEdits: edits };
  }
  const instead = String(body.text ?? "").trim().slice(0, 20000);
  if (choice === "instead" && instead) return { reply: { type: "permission", allow: false }, said: "No, and told the agent what to do instead", instead };
  if (choice === "no") return { reply: { type: "permission", allow: false }, said: "No" };
  throw new Error("choose yes, always, no or instead with a text");
}

function question(ask: Ask, body: any): Answered {
  const questions = ask.questions ?? [];
  if (body.dismiss === true) return { reply: { type: "answer", answers: questions.map(() => []) }, said: "Dismissed without an answer" };
  const given = Array.isArray(body.answers) ? body.answers : [];
  if (given.length !== questions.length) throw new Error(`answer each of the ${questions.length} questions`);
  const answers = given.map((picks: unknown) => (Array.isArray(picks) ? picks : [picks]).map((pick) => String(pick).slice(0, 4000)).filter(Boolean));
  const said = questions.map((item, index) => `${item.header || item.text}: ${answers[index].join(", ") || "no answer"}`).join("\n");
  return { reply: { type: "answer", answers }, said };
}

function review(body: any): Answered {
  const verdict = String(body.verdict ?? "");
  if (verdict === "dismiss") return { reply: { type: "review", verdict: "dismissed" }, said: "Dismissed" };
  if (verdict === "accept") return { reply: { type: "review", verdict: "manual" }, said: "Approved", mode: "accept_edits" };
  if (verdict === "bypass") return { reply: { type: "review", verdict }, said: "Yes, and use auto mode", mode: "bypass" };
  if (verdict === "manual") return { reply: { type: "review", verdict }, said: "Yes, and manually approve edits", mode: "default" };
  const comments = commentsOf(body.comments);
  const said = String(body.text ?? "").trim().slice(0, 20000);
  const text = [...comments.map((comment) => `On "${comment.quote}": ${comment.text}`), said].filter(Boolean).join("\n\n");
  if (verdict === "change" && text) return { reply: { type: "review", verdict, text }, said: said || "Stayed in plan mode", comments };
  throw new Error("choose bypass, manual or change with what to change");
}

export function commentsOf(given: unknown): Comment[] {
  if (!Array.isArray(given)) return [];
  return given
    .slice(0, 40)
    .map((each: any) => ({ quote: String(each?.quote ?? "").trim().slice(0, 2000), text: String(each?.text ?? "").trim().slice(0, 4000) }))
    .filter((each) => each.quote && each.text);
}

export function answered(ask: Ask, body: any): Answered {
  if (ask.ask === "permission") return permission(ask, body);
  if (ask.ask === "question") return question(ask, body);
  return review(body);
}
