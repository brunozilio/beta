import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { VARIABLE } from "../../src/brand";
import { main } from "../../example/readme";

const root = join(__dirname, "..", "..", "..", "..", "..");

test("the root README's example is example/readme.ts, importing the published package", () => {
  const readme = readFileSync(join(root, "README.md"), "utf8");
  const blocks = [...readme.matchAll(/```ts\n([\s\S]*?)```/g)].map((found) => found[1]);
  const example = readFileSync(join(__dirname, "..", "..", "..", "example", "readme.ts"), "utf8");
  assert.ok(blocks.includes(example.replaceAll('"../src/index"', '"@<name>/sdk"')));
});

test("the root README's example runs to completion against the engine", async (t) => {
  const program = process.env[`${VARIABLE}_BINARY`];
  if (program === undefined || !existsSync(program)) {
    t.skip(`set ${VARIABLE}_BINARY to a built engine to run the README's example`);
    return;
  }
  const printed: unknown[][] = [];
  const log = console.log;
  console.log = (...given: unknown[]) => void printed.push(given);
  try {
    await main();
  } finally {
    console.log = log;
  }
  const last = printed.at(-1)?.[0] as { status: string; output: { tracking: string } };
  assert.equal(last.status, "completed");
  assert.match(last.output.tracking, /^track-/);
});
