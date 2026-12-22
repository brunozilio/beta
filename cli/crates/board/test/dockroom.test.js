import assert from "node:assert/strict";
import { test } from "node:test";
import { holdDock, roomOf } from "../page/dockroom.js";

const box = (left, right) => ({ left, right, width: right - left });

test("the message box is told what stands on each side of the centre, and nothing while the centre is hidden", () => {
  assert.deepEqual(roomOf(box(56, 992), box(312.4, 688)), { before: 256, after: 304 });
  assert.deepEqual(roomOf(box(56, 992), box(56, 992)), { before: 0, after: 0 });
  assert.equal(roomOf(box(56, 992), box(0, 0)), null);
});

test("the room beside the centre is given to the panel and taken back", () => {
  const kept = {};
  const panel = { style: { setProperty: (name, value) => (kept[name] = value), removeProperty: (name) => delete kept[name] } };
  holdDock(panel, { before: 256, after: 304 });
  assert.deepEqual(kept, { "--dock-before": "256px", "--dock-after": "304px" });
  holdDock(panel, null);
  assert.deepEqual(kept, {});
});
