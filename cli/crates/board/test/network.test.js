import assert from "node:assert/strict";
import { test } from "node:test";
import { SILENCE, createHearing } from "../page/network.js";

test("a stream that went silent without an error is taken as lost, once per silence", () => {
  let now = 0;
  let lost = 0;
  const hearing = createHearing({ lost: () => (lost += 1), clock: () => now });
  now = SILENCE;
  hearing.check();
  assert.equal(lost, 0);
  hearing.hears();
  now += SILENCE;
  hearing.check();
  assert.equal(lost, 0);
  now += 1;
  hearing.check();
  hearing.check();
  assert.equal(lost, 1);
});
