import assert from "node:assert/strict";
import { test } from "node:test";
import { parse } from "../page/patch.js";
import { clustersOf, left, reviewed, startOf, stepped, tabsOf, touched } from "../page/reviewmap.js";
import { isVideo, picturesOf } from "../page/reviewshots.js";

const file = (path) => `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1 +1 @@\n-a\n+b\n`;
const FILES = parse(["api/vault.ts", "web/Toggle.tsx", "web/Step.tsx", "README.md"].map(file).join(""));
const MAP = {
  at: 1,
  start: 1,
  clusters: [
    { name: "Card vault", changes: ["Stores cards"], files: ["api/vault.ts"], stale: [], flows: [], captures: [], other: false },
    { name: "Save card toggle", changes: ["Off by default"], files: ["web/Toggle.tsx", "web/Step.tsx", "web/gone.tsx"], stale: ["web/Step.tsx"], flows: [{ name: "Checkout", steps: ["Open", "Pay"] }], captures: [{ before: "a.png", after: "b.png", caption: "Toggle" }, { after: "c.png" }], other: false },
    { name: "", changes: [], files: ["README.md"], stale: [], flows: [], captures: [], other: true },
  ],
};

test("a review map becomes clusters of the files in the diff, the start one first and the unplaced ones last", () => {
  const clusters = clustersOf(MAP, FILES);
  assert.deepEqual(
    clusters.map((cluster) => [cluster.name, cluster.files.map((each) => each.path)]),
    [
      ["Card vault", ["api/vault.ts"]],
      ["Save card toggle", ["web/Toggle.tsx", "web/Step.tsx"]],
      ["Other changes", ["README.md"]],
    ],
  );
  assert.equal(startOf(MAP, clusters), 1);
  assert.deepEqual(clustersOf(null, FILES), []);
  assert.deepEqual(clustersOf(MAP, []), []);
});

test("a cluster is reviewed once all its files are viewed, and what is left is counted", () => {
  const clusters = clustersOf(MAP, FILES);
  const seen = new Set(["api/vault.ts", "web/Toggle.tsx"]);
  const viewed = (path) => seen.has(path);
  assert.equal(reviewed(clusters[0], viewed), true);
  assert.equal(reviewed(clusters[1], viewed), false);
  assert.equal(left(clusters, viewed), 2);
});

test("only a cluster with captures or flows offers those tabs, and stepping stays inside the list", () => {
  const clusters = clustersOf(MAP, FILES);
  assert.deepEqual(tabsOf(clusters[0]).map(([id]) => id), ["code"]);
  assert.deepEqual(tabsOf(clusters[1]).map(([id]) => id), ["code", "preview", "flows"]);
  assert.deepEqual(picturesOf(clusters[1]).map((each) => `${each.index}:${each.side}:${each.name}`), ["0:before:a.png", "0:after:b.png", "1:after:c.png"]);
  const picked = { captures: [{ before: "a.png", after: "b.png", picked: "p.png" }, { picked: "q.png" }] };
  assert.deepEqual(picturesOf(picked).map((each) => `${each.index}:${each.side}`), ["0:before", "0:picked", "0:after", "1:picked"]);
  assert.equal(stepped(3, 2, 1), 2);
  assert.equal(stepped(3, 0, -1), 0);
  assert.equal(stepped(3, 1, 1), 2);
});

test("a cluster highlights the steps of its flows it touches, and a map recorded without them highlights none", () => {
  const touching = { ...MAP, clusters: MAP.clusters.map((each, at) => (at === 1 ? { ...each, touches: [{ flow: "Checkout", step: 2 }] } : each)) };
  const [, toggle] = clustersOf(touching, FILES);
  const flow = toggle.flows[0];
  assert.deepEqual(flow.steps.map((_, at) => touched(toggle, flow, at)), [false, true]);
  const [, before] = clustersOf(MAP, FILES);
  assert.deepEqual(before.touches, []);
  assert.deepEqual(flow.steps.map((_, at) => touched(before, flow, at)), [false, false]);
});

test("a recording is told from a picture by its name, and a screen without a capture keeps its reason", () => {
  assert.deepEqual(["a.mp4", "b.WEBM", "c.png", "mp4.gif"].map(isVideo), [true, true, false, false]);
  const missing = { ...MAP, clusters: MAP.clusters.map((each, at) => (at === 0 ? { ...each, uncaptured: "" } : each)) };
  assert.deepEqual(clustersOf(missing, FILES).map((each) => each.uncaptured), ["", null, null]);
});
