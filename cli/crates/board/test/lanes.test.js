import assert from "node:assert/strict";
import { test } from "node:test";
import { stepped } from "../page/lanes.js";

test("the limit goes from one to eight and then to none, and stops at both ends", () => {
  const up = [1];
  while (up.at(-1)) up.push(stepped(up.at(-1), 1));
  assert.deepEqual(up, [1, 2, 3, 4, 5, 6, 7, 8, 0]);
  assert.deepEqual([stepped(1, -1), stepped(0, 1), stepped(0, -1), stepped(null, -1)], [1, 0, 8, 8]);
});
