import assert from "node:assert/strict";
import { test } from "node:test";
import { all, any, contains, duration, eq, exists, ge, gt, isIn, le, lt, ne, not } from "../../src/flow/index";

test("conditions are the engine's JSON, joined by all, any and not", () => {
  assert.deepEqual(eq("steps.charge.status", "ok"), { path: "steps.charge.status", op: "eq", value: "ok" });
  assert.deepEqual(all(gt("input.amount", 10), any(lt("input.amount", 100), ne("input.kind", "gift")), not(exists("signals.stop"))), {
    all: [
      { path: "input.amount", op: "gt", value: 10 },
      {
        any: [
          { path: "input.amount", op: "lt", value: 100 },
          { path: "input.kind", op: "ne", value: "gift" },
        ],
      },
      { not: { path: "signals.stop", op: "exists" } },
    ],
  });
  assert.deepEqual(isIn("input.country", ["BR", "PT"]), { path: "input.country", op: "in", value: ["BR", "PT"] });
  assert.deepEqual(contains("input.tags", "vip"), { path: "input.tags", op: "contains", value: "vip" });
  assert.deepEqual(
    [ge("input.a", 1), le("input.a", 2)],
    [
      { path: "input.a", op: "ge", value: 1 },
      { path: "input.a", op: "le", value: 2 },
    ],
  );
});

test("a condition over a path outside the state, or with nothing to join, is refused", () => {
  assert.throws(() => eq("charge.status", "ok"), /start it with input, steps or signals/);
  assert.throws(() => eq("steps..status", "ok"), /not a state path/);
  assert.throws(() => all(), /needs at least one condition/);
  assert.throws(() => isIn("input.a", "x" as unknown as string[]), /takes a list/);
});

test("durations read milliseconds and text with units, alone or together", () => {
  assert.equal(duration(1500), 1500);
  assert.equal(duration("250ms"), 250);
  assert.equal(duration("30s"), 30_000);
  assert.equal(duration("5m"), 300_000);
  assert.equal(duration("2h"), 7_200_000);
  assert.equal(duration("7d"), 604_800_000);
  assert.equal(duration("1w"), 604_800_000);
  assert.equal(duration("1h30m"), 5_400_000);
  assert.equal(duration("1.5s"), 1500);
  assert.equal(duration("1m 30s"), 90_000);
  for (const wrong of ["", "5", "5x", "s", "-1s", "1.5"]) assert.throws(() => duration(wrong), /write it as milliseconds/);
  assert.throws(() => duration(1.5), /whole milliseconds/);
  assert.throws(() => duration(Number.NaN), /whole milliseconds/);
});
