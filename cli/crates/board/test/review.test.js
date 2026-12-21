import assert from "node:assert/strict";
import { test } from "node:test";
import { parse } from "../page/patch.js";
import { fakeDom } from "./fakedom.js";
import { approveBlocked, bubblesView, deliverBlocked, fingerprint, mergeBlocked, messageOf, queued, rowsOf, sendBlocked, stale, totals, viewedNow } from "../page/reviewfiles.js";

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

test("notes are sent as one message, each quoted with its file and line, and asking for changes says so", () => {
  const notes = [
    { path: "src/a.ts", side: "new", line: 3, code: "  dos", text: "Spell it out" },
    { path: "src/a.ts", side: "old", line: 2, code: "one", text: "Why remove this?\nIt was used." },
  ];
  const said = messageOf(notes);
  assert.match(said, /^Review notes on your changes\./);
  assert.match(said, /\n\n1\. src\/a\.ts, line 3:\n {3}> dos\n {3}Spell it out/);
  assert.match(said, /\n\n2\. src\/a\.ts, removed line 2:\n {3}> one\n {3}Why remove this\?\n {3}It was used\./);
  assert.match(messageOf(notes, true), /^Changes are requested before this can be merged\./);
});

test("sent notes leave the queue and are forgotten once their file changes again", () => {
  const files = parse(DIFF);
  const print = fingerprint(files[0].text);
  const notes = [
    { id: "1", path: "src/a.ts", print, sent: 5 },
    { id: "2", path: "src/a.ts", print: "older", sent: 5 },
    { id: "3", path: "src/a.ts", print: "older" },
  ];
  assert.deepEqual(queued(notes).map((note) => note.id), ["3"]);
  assert.deepEqual(stale(notes, files).map((note) => note.id), ["1", "3"]);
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
  assert.equal(deliverBlocked({ state: "idle" }, look), "Your role may not open pull requests");
});

test("each note waiting for the agent is a bubble beside the face of whoever wrote it, and a click shows it on its line", () => {
  fakeDom();
  const ana = { id: "ana", name: "Ana Lima" };
  const notes = [
    { id: "n1", path: "src/a.ts", line: 3, text: "Off by default", by: ana },
    { id: "n2", path: "web/b.tsx", line: 9, text: "Show the brand", by: ana },
  ];
  const revealed = [];
  const faces = [];
  const list = bubblesView(notes, { face: (by) => (faces.push(by.name), document.createElement("span")), onReveal: (note) => revealed.push(note.id) });
  const bubbles = list.querySelectorAll(".rv-bubble");
  assert.deepEqual(bubbles.map((bubble) => bubble.textContent), ["Off by default", "Show the brand"]);
  assert.deepEqual(faces, ["Ana Lima", "Ana Lima"]);
  assert.deepEqual(bubbles.map((bubble) => bubble.dataset.tip ?? bubble.getAttribute("data-tip")), ["a.ts:3", "b.tsx:9"]);
  bubbles[1].click();
  assert.deepEqual(revealed, ["n2"]);
});
