import { describe, expect, test } from "bun:test";
import { fold, lines, type Folded } from "./events";
import type { Item } from "./types";

function folded(events: any[]): { items: Item[]; folded: Folded } {
  const items: Item[] = [];
  const state: Folded = {};
  for (const event of events) fold(items, event, state);
  return { items, folded: state };
}

describe("folding the agent's events", () => {
  test("streamed text pieces join into one item", () => {
    const { items } = folded([
      { type: "text", text: "Hello " },
      { type: "text", text: "there" },
    ]);
    expect(items).toHaveLength(1);
    expect(items[0]).toMatchObject({ kind: "text", text: "Hello there" });
  });

  test("a result closes the most recent open call of the same tool", () => {
    const { items } = folded([
      { type: "tool_use", name: "REPL", input: { code: "x" } },
      { type: "tool_use", name: "Read", input: { file_path: "a.txt" } },
      { type: "tool_result", name: "Read", ok: true, text: "hello" },
      { type: "tool_result", name: "REPL", ok: false, text: "boom" },
    ]);
    expect(items[0]).toMatchObject({ name: "REPL", status: "failed", output: "boom" });
    expect(items[1]).toMatchObject({ name: "Read", status: "done", output: "hello" });
  });

  test("the plan comes from the plan file written before ExitPlanMode", () => {
    const { folded: state } = folded([
      { type: "tool_use", name: "Write", input: { file_path: ".agents/plans/free.md", content: "# Plan" } },
      { type: "tool_use", name: "ExitPlanMode", input: {} },
    ]);
    expect(state.planPath).toBe(".agents/plans/free.md");
    expect(state.plan).toBeUndefined();
  });

  test("a plan passed to ExitPlanMode wins", () => {
    const { folded: state } = folded([{ type: "tool_use", name: "ExitPlanMode", input: { plan: "# Given" } }]);
    expect(state.plan).toBe("# Given");
  });

  test("the result ends every call still running and keeps the cost", () => {
    const { items, folded: state } = folded([
      { type: "agent_start", id: "a", agent: "explore", label: "Look around" },
      { type: "result", text: "Done", duration_ms: 1200, usage: { cost: 0.5 } },
    ]);
    expect(items[0]).toMatchObject({ kind: "agent", status: "done" });
    expect(items[1]).toMatchObject({ kind: "result", text: "Done", cost: 0.5, duration: 1200 });
    expect(state.result).toBe("Done");
  });

  test("telemetry notes stay out of the timeline", () => {
    const { items } = folded([{ type: "note", text: "Telemetry was not sent: refused" }]);
    expect(items).toHaveLength(0);
  });

  test("a partial line waits for the rest", () => {
    expect(lines('{"a":1}\n{"b"')).toEqual({ complete: ['{"a":1}'], rest: '{"b"' });
  });

  test("a permission request becomes a pending ask the run waits on", () => {
    const { items, folded: state } = folded([{ type: "permission", id: 3, tool: "Edit", input: { file_path: "/w/a.ts" }, preview: null, reason: null }]);
    expect(items[0]).toMatchObject({ kind: "ask", ask: "permission", asked: 3, status: "pending", tool: "Edit" });
    expect(state.asked).toBe(items[0]);
  });

  test("a question keeps its choices for the board to show", () => {
    const questions = [{ header: "Store", text: "Where?", choices: [{ label: "Disk", description: "" }], multi: false }];
    const { items } = folded([{ type: "question", id: 1, questions }]);
    expect(items[0]).toMatchObject({ kind: "ask", ask: "question", questions });
  });

  test("a plan review hands its pages over as the plan", () => {
    const { folded: state } = folded([{ type: "review", id: 2, pages: [{ name: "Plan", text: "# Do it" }] }]);
    expect(state.plan).toBe("# Do it");
  });

  test("the result keeps the session id and expires what was never answered", () => {
    const { items, folded: state } = folded([
      { type: "permission", id: 1, tool: "Bash", input: {} },
      { type: "result", text: "done", session: "s-1", usage: { cost: 0.1 }, duration_ms: 5 },
    ]);
    expect(state.session).toBe("s-1");
    expect(items[0]).toMatchObject({ status: "expired" });
  });
});

describe("folding what a command says", () => {
  test("a command's output and notices become console lines and a brief is withdrawn", () => {
    const { items } = folded([
      { type: "print", text: "jira  rest  ready" },
      { type: "brief", text: "Checking..." },
      { type: "withdraw" },
      { type: "notice", text: "Connected" },
    ]);
    expect(items.map((item) => item.kind === "console" && item.tone)).toEqual(["print", "notice"]);
  });

  test("a dialog stays pending until it is closed and done closes whatever is left", () => {
    const { items, folded: state } = folded([
      { type: "dialog", id: 1, kind: "pick", title: "Model", choices: ["a", "b"] },
      { type: "dialog_closed", id: 1 },
      { type: "dialog", id: 2, kind: "text", title: "Name" },
      { type: "done", line: "/rename", ok: false, error: "no title" },
    ]);
    expect(items[0]).toMatchObject({ kind: "dialog", asked: 1, status: "closed" });
    expect(items[1]).toMatchObject({ kind: "dialog", asked: 2, status: "closed" });
    expect(items[2]).toMatchObject({ kind: "error", text: "no title" });
    expect(state.done).toEqual({ ok: false, error: "no title" });
  });
});
