import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.ResizeObserver = class {
  observe() {}
};
const { approvable, awaited, made, roundsOf } = await import("../page/made.js");
const { viewOf } = await import("../page/cardview.js");
const { reachOf, reviewState, stagesOf } = await import("../page/stages.js");
const { waitsOf } = await import("../page/waiting.js");
const { taskStep } = await import("../page/nextstep.js");
const { asideOf } = await import("../page/aside.js");
const { DRIVEN, DRIVER } = await import("../page/driver.js");
const { preview } = await import("../page/preview.js");
const { paperOf } = await import("../page/paper.js");
const { mp4 } = await import("../page/mp4.js");
const { sizeOf } = await import("../page/filming.js");
const { fileName } = await import("../page/saving.js");

const round = { at: 5, kind: "image", caption: "", files: [{ file: "a.svg" }] };
const card = (rest) => ({ id: "t", column: "review", state: "idle", making: "image", items: [{ id: "r", kind: "result", at: 5 }], pieces: [round], worktree: "/w", trees: [], ...rest });
const who = { me: "ana", may: { drive: true, approve: true } };

test("a task that makes something has four stages of its own and never a review of changes", () => {
  const stages = (column) => stagesOf(card({ column }));
  assert.deepEqual(stages("review").map((stage) => [stage.name, stage.when]), [["Brief", "past"], ["Creation", "past"], ["Approval", "now"], ["Deliver", "next"]]);
  assert.deepEqual(stages("done").map((stage) => stage.when), ["past", "past", "past", "past"]);
  assert.equal(reachOf(card({ column: "working" })), 1);
  assert.equal(reviewState(card(), { diff: "diff --git a/x b/x" }), "none");
  assert.equal(asideOf(card(), { diff: null }), "piece");
  assert.equal(asideOf(card({ pieces: [] }), { diff: "x" }), "");
});

test("a card from before, or of code, is what it was", () => {
  for (const making of [undefined, "", "code", "poster"]) assert.equal(made(card({ making })), "");
  assert.equal(roundsOf(card({ making: "code" })).length, 0);
  assert.equal(stagesOf(card({ making: undefined })).length, 5);
});

test("its card says what goes on in words that fit it and waits for the approval", () => {
  assert.equal(viewOf(card({ state: "running", column: "working" }), who).lead, "Creating");
  assert.equal(viewOf(card({ state: "failed", column: "working", items: [{ id: "e", kind: "error", text: "no picture" }] }), who).lead, "Failed");
  const ready = viewOf(card(), who);
  assert.deepEqual([ready.lead, ready.needs], ["Ready to approve", true]);
  assert.equal(viewOf(card({ column: "working", pieces: [] }), who).lead, "Needs your answer");
  assert.equal(approvable(card({ state: "running" })), false);
  assert.equal(awaited(card({ column: "done" })), "");
  assert.deepEqual(waitsOf(card()).map((wait) => wait.kind), ["result"]);
  assert.equal(taskStep(card(), who), "approve");
  assert.equal(taskStep(card(), { may: { drive: false } }), "");
});

test("the only script a frame may run is ours, told by its hash in both policies", () => {
  const hash = `sha256-${createHash("sha256").update(DRIVER).digest("base64")}`;
  assert.equal(DRIVEN, hash);
  const served = readFileSync(new URL("../../web/src/board.rs", import.meta.url), "utf8");
  assert.ok(served.includes(`script-src 'self' '${hash}';`));
  const frame = preview("<svg></svg>", { label: "a", driven: true }).children[0];
  assert.equal(frame.getAttribute("sandbox"), "allow-scripts allow-modals");
  const page = frame.getAttribute("srcdoc");
  assert.ok(page.includes(`script-src '${hash}'`) && page.includes("default-src 'none'"));
  assert.ok(page.indexOf("<script>") < page.indexOf("<svg>"));
});

test("a document turns its page breaks into pages on screen and on paper", () => {
  const page = paperOf("a.html", '<h2 style="page-break-before: always">A</h2><h2 style="break-after:page">B</h2>', 2);
  assert.ok(page.includes("break-before:var(--turn)") && page.includes("break-after:var(--turn)"));
  assert.ok(page.includes("--page:2"));
  assert.ok(paperOf("a.md", "# Plan\n<script>x</script>").includes("&lt;script&gt;"));
});

test("a video file has its boxes in order and points at its first frame", () => {
  const samples = [{ key: true, data: Uint8Array.of(7, 7, 7) }, { key: false, data: Uint8Array.of(8) }];
  const parts = mp4({ width: 1080, height: 1920, rate: 30, setup: Uint8Array.of(1, 2), samples });
  const whole = Buffer.concat(parts.map((part) => Buffer.from(part)));
  const boxes = [];
  for (let at = 0; at < whole.length; at += whole.readUInt32BE(at)) boxes.push(whole.toString("latin1", at + 4, at + 8));
  assert.deepEqual(boxes, ["ftyp", "moov", "mdat"]);
  const start = whole.readUInt32BE(whole.indexOf("stco") + 12);
  assert.deepEqual([...whole.subarray(start)], [7, 7, 7, 8]);
});

test("a drawing says its own size and a download takes a plain name", () => {
  assert.deepEqual(sizeOf('<svg xmlns="x" viewBox="0 0 1080 1350">'), { width: 1080, height: 1350 });
  assert.deepEqual(sizeOf("<svg width='300px' height='200'>"), { width: 300, height: 200 });
  assert.deepEqual(sizeOf("nothing"), { width: 1080, height: 1080 });
  assert.equal(fileName("Post do café: ../gelado!", "png"), "post-do-cafe-gelado.png");
  assert.equal(fileName("", "pdf"), "result.pdf");
});
