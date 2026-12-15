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
});
