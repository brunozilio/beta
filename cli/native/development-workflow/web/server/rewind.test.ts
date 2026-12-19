import { expect, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { rewind, run, since, snapshot } from "./git";

async function repository() {
  const path = mkdtempSync(join(tmpdir(), "board-rewind-"));
  await run(["git", "init", "--quiet"], path);
  writeFileSync(join(path, "a.ts"), "one\n");
  await run(["git", "add", "a.ts"], path);
  await run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "--quiet", "-m", "start"], path);
  return path;
}

test("a rewind lists what changed since the message and puts every file back as it was", async () => {
  const path = await repository();
  try {
    writeFileSync(join(path, "a.ts"), "one\nhalf\n");
    const tree = await snapshot(path);
    writeFileSync(join(path, "a.ts"), "two\nthree\n");
    writeFileSync(join(path, "b.ts"), "new\n");
    const listed = await since(path, tree);
    expect(listed).toEqual([
      { path: "a.ts", status: "M", added: 2, removed: 2 },
      { path: "b.ts", status: "A", added: 1, removed: 0 },
    ]);
    await rewind(path, tree);
    expect(readFileSync(join(path, "a.ts"), "utf8")).toBe("one\nhalf\n");
    expect(existsSync(join(path, "b.ts"))).toBe(false);
    expect(await since(path, tree)).toEqual([]);
    const status = await run(["git", "diff", "--cached", "--name-only"], path);
    expect(status.out).toBe("");
  } finally {
    rmSync(path, { recursive: true, force: true });
  }
});

test("a program the machine does not have is an answer, not a crash", async () => {
  const ran = await run(["no-such-program-here"], tmpdir());
  expect(ran.ok).toBe(false);
  expect(ran.err).toContain("is not installed");
});
