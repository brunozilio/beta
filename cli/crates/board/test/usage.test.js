import assert from "node:assert/strict";
import { test } from "node:test";
import { nearest, parted, pointsOf, shareOf, sized, traced } from "../page/usage.js";

test("an amount is said in gigabytes, or in megabytes when it is small", () => {
  assert.match(sized(7.8 * 1024 ** 3), /7\.8/);
  assert.match(sized(300 * 1024 ** 3), /^300\D/);
  assert.match(sized(61.4 * 1024 ** 2), /^61\D/);
  assert.equal(parted(148.2), "148%");
  assert.deepEqual([shareOf({ used: 1, total: 4 }), shareOf({ problem: "x" }), shareOf(null)], [25, 0, 0]);
});

test("the line leaves out what was not read and goes from the first point to the last", () => {
  const history = [{ at: 0, memory: 0 }, { at: 60, memory: null }, { at: 120, memory: 140 }];
  const points = pointsOf(history, "memory");
  assert.deepEqual(points, [{ at: 0, share: 0 }, { at: 120, share: 100 }]);
  assert.equal(traced(points), "M0.0 53.0L300.0 3.0");
  assert.deepEqual(pointsOf(null, "memory"), []);
});

test("a look at the line finds the point nearest to it", () => {
  const points = [0, 10, 20, 100].map((at) => ({ at, share: 1 }));
  assert.deepEqual([-1, 0.12, 0.5, 2].map((part) => nearest(points, part)), [0, 1, 2, 3]);
});
