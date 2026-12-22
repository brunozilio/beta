import assert from "node:assert/strict";
import { test } from "node:test";
import { parse } from "../page/patch.js";
import { fakeDom } from "./fakedom.js";
import { approveBlocked, bubblesView, chipsOf, deliverBlocked, fingerprint, mergeBlocked, openOn, openThreads, pending, rowsOf, sendBlocked, totals, viewedNow } from "../page/reviewfiles.js";

const DIFF = "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -1,4 +1,5 @@\n keep\n-one\n-two\n+uno\n+dos\n+tres\n tail\ndiff --git a/b.rs b/b.rs\nnew file mode 100644\n--- /dev/null\n+++ b/b.rs\n@@ -0,0 +1 @@\n+fn b() {}\n";
const drive = { approve: true, drive: true, manage: false };
const look = { approve: false, drive: false, manage: false };

test("a split view pairs removed lines with the added ones beside them and keeps context on both sides", () => {
  const [file] = parse(DIFF);
  const tokens = file.hunks[0].lines.map((line) => ({ line }));
  const rows = rowsOf(tokens).map((row) => [row.left?.line.text ?? null, row.right?.line.text ?? null]);
  assert.deepEqual(rows, [
    ["keep", "keep"],
    ["one", "uno"],
    ["two", "dos"],
    [null, "tres"],
    ["tail", "tail"],
  ]);
});

test("a file stays viewed only while its diff is the one that was viewed", () => {
  const files = parse(DIFF);
  const saved = { "src/a.ts": fingerprint(files[0].text), "b.rs": "old", "gone.rs": "x" };
  assert.deepEqual(Object.keys(viewedNow(saved, files)), ["src/a.ts"]);
  assert.notEqual(fingerprint("a"), fingerprint("b"));
  assert.deepEqual(totals(files), { added: 4, removed: 2 });
});

test("the notes for the agent are the open threads, and one waits to be sent until it is sent and again after a reply", () => {
  const said = (text) => ({ id: text, text, by: { id: "ana", name: "Ana" } });
  const threads = [
    { id: "a", rev: 1, sent: 0, resolved: null, comments: [said("Off by default")] },
    { id: "b", rev: 2, sent: 2, resolved: null, comments: [said("Show the brand"), said("Done")] },
    { id: "c", rev: 3, sent: 2, resolved: null, comments: [said("Index it"), said("Why?"), said("Speed")] },
    { id: "d", rev: 1, sent: 0, resolved: { by: { id: "ivo" }, at: 1 }, comments: [said("Fine")] },
  ];
  assert.deepEqual(openThreads(threads).map((thread) => thread.id), ["a", "b", "c"]);
  assert.deepEqual(openThreads(threads).filter(pending).map((thread) => thread.id), ["a", "c"]);
  assert.deepEqual(openThreads(undefined), []);
});

test("reactions show as counted chips in a fixed order, marked when one is mine", () => {
  const reactions = { rocket: [{ id: "ivo", name: "Ivo" }], "+1": [{ id: "ana", name: "Ana" }, { id: "ivo", name: "Ivo" }], skull: [{ id: "x" }], eyes: [] };
  const chips = chipsOf(reactions, "ana");
  assert.deepEqual(chips.map((chip) => [chip.kind, chip.count, chip.mine]), [["+1", 2, true], ["rocket", 1, false]]);
  assert.deepEqual(chips[0].names, ["Ana", "Ivo"]);
  assert.deepEqual(chipsOf(undefined, "ana"), []);
});

test("merging says why it cannot happen yet", () => {
  const pull = (more) => ({ pull: { number: 4, state: "OPEN", checks: "passing", ...more } });
  assert.equal(mergeBlocked(pull({}), drive), "");
  assert.equal(mergeBlocked(pull({}), look), "Your role may not merge");
  assert.equal(mergeBlocked(pull({ checks: "failing" }), drive), "Checks are failing");
  assert.equal(mergeBlocked(pull({ checks: "pending" }), drive), "Checks are still running");
  assert.equal(mergeBlocked(pull({ state: "CLOSED" }), drive), "The pull request is closed");
  assert.equal(mergeBlocked(pull({ state: "MERGED" }), drive), "Already merged");
  assert.equal(mergeBlocked({ pull: null }, drive), "There is no pull request yet");
});

test("sending, approving and opening a pull request each say why they wait", () => {
  assert.equal(sendBlocked(0, drive), "Add a note on a changed line first");
  assert.equal(sendBlocked(2, look), "Your role may not message the agent");
  assert.equal(sendBlocked(2, drive), "");
  assert.equal(approveBlocked({ column: "done" }, drive), "Already done");
  assert.equal(approveBlocked({ column: "review" }, drive), "");
  assert.equal(deliverBlocked({ state: "running" }, drive), "Wait for the agent to finish");
  assert.equal(deliverBlocked({ state: "waiting" }, drive), "Answer the agent first");
  assert.equal(deliverBlocked({ state: "idle" }, drive), "");
  assert.equal(deliverBlocked({ state: "idle" }, look), "Your role may not open pull requests");
});

test("each open thread is a bubble beside the face of whoever opened it, a sent one quieter, and a click shows it on its line", () => {
  fakeDom();
  const ana = { id: "ana", name: "Ana Lima" };
  const ivo = { id: "ivo", name: "Ivo" };
  const threads = [
    { id: "t1", path: "src/a.ts", line: 3, rev: 1, sent: 0, comments: [{ id: "c1", text: "Off by default", by: ana }] },
    { id: "t2", path: "web/b.tsx", line: 9, rev: 2, sent: 2, comments: [{ id: "c2", text: "Show the brand", by: ivo }, { id: "c3", text: "Ok", by: ana }] },
  ];
  const revealed = [];
  const faces = [];
  const list = bubblesView(threads, { face: (by) => (faces.push(by.name), document.createElement("span")), waiting: pending, onReveal: (thread) => revealed.push(thread.id) });
  const bubbles = list.querySelectorAll(".rv-bubble");
  assert.deepEqual(bubbles.map((bubble) => bubble.querySelector(".rv-bubble-text").textContent), ["Off by default", "Show the brand"]);
  assert.deepEqual(faces, ["Ana Lima", "Ivo"]);
  assert.equal(bubbles[0].getAttribute("data-tip"), "a.ts:3");
  assert.match(bubbles[1].getAttribute("data-tip"), /^b\.tsx:9 · Sent$/);
  assert.deepEqual(list.querySelectorAll(".rv-bubble-row").map((row) => row.className.includes("sent")), [false, true]);
  bubbles[1].click();
  assert.deepEqual(revealed, ["t2"]);
});

test("the plus on a line whose only thread is resolved starts a new thread instead of reopening it", () => {
  const anchor = { side: "new", line: 3 };
  const resolved = { id: "t1", path: "src/a.ts", side: "new", line: 3, resolved: true, comments: [{ id: "c1", text: "done" }] };
  const open = { id: "t2", path: "src/a.ts", side: "new", line: 3, resolved: false, comments: [{ id: "c2", text: "and this" }] };
  const elsewhere = { id: "t3", path: "src/b.ts", side: "new", line: 3, resolved: false, comments: [] };
  const outdated = { id: "t4", path: "src/a.ts", side: "new", line: 3, outdated: true, comments: [] };
  assert.equal(openOn([resolved, elsewhere, outdated], "src/a.ts", anchor), null);
  assert.equal(openOn([resolved, open], "src/a.ts", anchor), open);
  assert.equal(openOn([resolved, open], "src/a.ts", { side: "old", line: 3 }), null);
});
