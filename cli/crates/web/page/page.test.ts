import { expect, test } from "bun:test";
import { blocks } from "./dom.js";
import { fresh, take } from "./talk.js";

const all = (events: object[]) => events.reduce((view, event) => take(view, event), fresh());

test("pieces of an answer grow one item and a tool result closes its own call", () => {
  const view = all([
    { type: "prompt", text: "go" },
    { type: "turn_start" },
    { type: "text", text: "on " },
    { type: "text", text: "it" },
    { type: "tool_call", name: "Bash", args: { command: "ls" } },
    { type: "tool_result", name: "Bash", ok: true, text: "a" },
  ]);
  expect(view.items.map((each: { kind: string }) => each.kind)).toEqual(["prompt", "text", "tool"]);
  expect(view.items[1].text).toBe("on it");
  expect(view.items[2]).toMatchObject({ ok: true, result: "a" });
  expect(view.working).toBe(true);
});

test("a snapshot replaces what was shown and keeps the settings", () => {
  const view = all([{ type: "settings", mode: "plan" }, { type: "prompt", text: "old" }]);
  take(view, { type: "snapshot", events: [{ type: "prompt", text: "new" }] });
  expect(view.items).toEqual([{ kind: "prompt", text: "new" }]);
  expect(view.settings.mode).toBe("plan");
});

test("a question is asked once and goes when anyone answers it", () => {
  const ask = { type: "permission", id: 3, tool: "Bash" };
  const view = all([ask, ask]);
  expect(view.asks.length).toBe(1);
  take(view, { type: "answered", id: 3 });
  expect(view.asks).toEqual([]);
});

test("an event nobody knows yet is skipped", () => {
  expect(all([{ type: "from the future" }]).items).toEqual([]);
});

test("text splits into paragraphs, lists, headings and code, an open fence included", () => {
  const found = blocks("# Plan\n\none\ntwo\n\n- a\n- b\n```js\nx < 1\n");
  expect(found.map((each: { kind: string }) => each.kind)).toEqual(["heading", "text", "list", "code"]);
  expect(found[3].text).toBe("x < 1\n");
});
