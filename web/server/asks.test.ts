import { describe, expect, test } from "bun:test";
import { allowedAlready, answered, pending, type Ask } from "./asks";
import { blank } from "./flow";

function ask(fields: Partial<Ask>): Ask {
  return { id: "i", kind: "ask", ask: "permission", asked: 1, status: "pending", at: 0, ...fields } as Ask;
}

describe("answering what the agent asks", () => {
  test("allowing all edits allows an edit and remembers it for the session", () => {
    const given = answered(ask({ tool: "Edit" }), { choice: "always" });
    expect(given.reply).toEqual({ type: "permission", allow: true });
    expect(given.allowEdits).toBe(true);
  });

  test("allowing always does not widen a command into every command", () => {
    expect(answered(ask({ tool: "Bash" }), { choice: "always" }).allowEdits).toBeFalsy();
  });

  test("telling the agent what to do instead denies and carries the words", () => {
    const given = answered(ask({ tool: "Write" }), { choice: "instead", text: "use a fixture" });
    expect(given.reply).toEqual({ type: "permission", allow: false });
    expect(given.instead).toBe("use a fixture");
  });

  test("dismissing a question answers none of it and dismissing a plan leaves plan mode untouched", () => {
    const questions = [{ header: "A", text: "a?", choices: [], multi: false }, { header: "B", text: "b?", choices: [], multi: true }];
    const given = answered(ask({ ask: "question", questions }), { dismiss: true });
    expect(given.reply).toEqual({ type: "answer", answers: [[], []] });
    expect(given.said).toBe("Dismissed without an answer");
    const plan = answered(ask({ ask: "review" }), { verdict: "dismiss" });
    expect(plan.reply).toEqual({ type: "review", verdict: "dismissed" });
    expect(plan.mode).toBeUndefined();
  });

  test("a question needs one answer list per question", () => {
    const questions = [{ header: "A", text: "a?", choices: [], multi: false }, { header: "B", text: "b?", choices: [], multi: true }];
    expect(() => answered(ask({ ask: "question", questions }), { answers: [["x"]] })).toThrow();
    expect(answered(ask({ ask: "question", questions }), { answers: [["x"], ["y", "z"]] }).reply).toEqual({ type: "answer", answers: [["x"], ["y", "z"]] });
  });

  test("a plan review maps the approvals to the modes they leave", () => {
    expect(answered(ask({ ask: "review" }), { verdict: "bypass" }).mode).toBe("bypass");
    expect(answered(ask({ ask: "review" }), { verdict: "manual" }).mode).toBe("default");
    expect(() => answered(ask({ ask: "review" }), { verdict: "change" })).toThrow();
  });

  test("edits pass without asking once the session allows them", () => {
    const card = blank({ title: "t", allowEdits: true });
    expect(allowedAlready(card, ask({ tool: "Edit" }))).toBe(true);
    expect(allowedAlready(card, ask({ tool: "Bash" }))).toBe(false);
  });

  test("the pending ask is the newest one not yet answered", () => {
    const card = blank({ title: "t" });
    card.items.push(ask({ asked: 1, status: "answered" }), ask({ asked: 2 }));
    expect(pending(card)?.asked).toBe(2);
    expect(pending(card, 1)).toBeUndefined();
  });
});

test("comments on the plan keep it in planning and reach the agent with the text they quote", () => {
  const given = answered({ ask: "review" } as any, { verdict: "change", comments: [{ quote: "never below zero", text: "Keep the leftover balance on the card" }, { quote: "", text: "dropped" }] });
  expect(given.mode).toBeUndefined();
  expect(given.comments).toEqual([{ quote: "never below zero", text: "Keep the leftover balance on the card" }]);
  expect(given.reply).toEqual({ type: "review", verdict: "change", text: 'On "never below zero": Keep the leftover balance on the card' });
});
