import assert from "node:assert/strict";
import { test } from "node:test";
import { permitted, refused, spoken, within } from "../page/permitted.js";

const run = (id, command) => ({ id, kind: "tool", name: "Bash", input: { command } });
const ask = (id, command, more = {}) => ({ id, kind: "ask", ask: "permission", tool: "Bash", input: { command }, status: "answered", answer: "Yes", ...more });

test("an answer goes to the command it was about, each command with its own", () => {
  const items = [run("a", "ls"), run("b", "pwd"), ask("k1", "ls"), ask("k2", "pwd"), run("c", "ls"), ask("k3", "ls"), ask("k4", "gone"), ask("k5", "ls", { status: "pending" })];
  assert.deepEqual([...permitted(items)].map(([tool, found]) => [tool, found.id]), [["a", "k1"], ["b", "k2"], ["c", "k3"]]);
  assert.deepEqual([...permitted([ask("k", "ls"), run("a", "ls")])].map(([tool, found]) => [tool, found.id]), [["a", "k"]]);
});

test("only a refusal, a lasting answer or none at all is told in words", () => {
  assert.equal(spoken({ status: "answered", choice: "yes" }), false);
  assert.equal(spoken({ status: "answered" }), false);
  assert.equal(spoken({ status: "answered", choice: "always" }), true);
  assert.ok(refused({ status: "answered", choice: "no" }) && refused({ status: "answered", choice: "instead" }) && refused({ status: "expired" }));
});

test("a command is shown without going first to the task's own folder", () => {
  const root = "/home/ana/tasks/pay-1";
  assert.equal(within(`cd ${root}/api && npm test`, root), "npm test");
  assert.equal(within(`cd "${root}" ; ls`, root), "ls");
  assert.equal(within(`cd '${root}/a b' &&\n  make`, root), "make");
  assert.equal(within(`cd ${root}-2 && ls`, root), `cd ${root}-2 && ls`);
  assert.equal(within("cd /etc && ls", root), "cd /etc && ls");
  assert.equal(within(`cd ${root}/api`, root), `cd ${root}/api`);
  assert.equal(within("cd api && ls", root), "cd api && ls");
  assert.equal(within("ls", ""), "ls");
});
