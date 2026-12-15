import assert from "node:assert/strict";
import { appendFileSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { hostname, tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { ConflictError, fileJournal, memoryJournal } from "../src/index";
import { locked } from "../src/journals/lock";
import type { Entry, Journal } from "../src/types";

function entry(seq: number, type = "TimerFired"): Entry {
  if (type === "WorkflowStarted") return { seq, at: 1000 + seq, event: { type, name: "w", version: 1, input: null } };
  if (type === "WorkflowCompleted") return { seq, at: 1000 + seq, event: { type, output: "done" } };
  return { seq, at: 1000 + seq, event: { type: "TimerFired", timer: `t${seq}` } };
}

async function conflicts(journal: Journal): Promise<void> {
  await journal.append("r1", 0, [entry(1, "WorkflowStarted"), entry(2)]);
  await assert.rejects(Promise.resolve().then(() => journal.append("r1", 1, [entry(2)])), /r1 ends at 2, not 1/);
  try {
    await journal.append("r1", 0, [entry(1)]);
    assert.fail("an append at a stale end went through");
  } catch (error) {
    assert.ok(error instanceof ConflictError);
    assert.deepEqual((error as ConflictError).data, { kind: "conflict" });
  }
  await assert.rejects(Promise.resolve().then(() => journal.append("r1", 2, [entry(5)])), /sequence 5 where 3 belongs/);
  assert.deepEqual(await journal.read("r1"), [entry(1, "WorkflowStarted"), entry(2)]);
  assert.deepEqual(await journal.read("never"), []);
  await journal.append("r2", 0, [entry(1, "WorkflowStarted"), entry(2, "WorkflowCompleted")]);
  assert.deepEqual(await journal.open(), ["r1"]);
}

function folder(): string {
  return mkdtempSync(join(tmpdir(), "betaflow-journal-"));
}

test("the memory journal appends only at the expected end and lists the runs still open", async () => {
  await conflicts(memoryJournal());
});

test("the memory journal hands out copies, so a caller cannot change what it keeps", async () => {
  const journal = memoryJournal();
  const given = [entry(1, "WorkflowStarted")];
  await journal.append("r", 0, given);
  (given[0].event as { name: string }).name = "changed";
  const read = await journal.read("r");
  (read[0].event as { name: string }).name = "changed";
  assert.equal(((await journal.read("r"))[0].event as { name: string }).name, "w");
});

test("the file journal appends only at the expected end, lists the open runs and keeps them across reopening", async () => {
  const dir = folder();
  try {
    await conflicts(fileJournal(dir));
    const again = fileJournal(dir);
    assert.deepEqual(await again.read("r1"), [entry(1, "WorkflowStarted"), entry(2)]);
    await again.append("r1", 2, [entry(3, "WorkflowCompleted")]);
    assert.deepEqual(await fileJournal(dir).open(), []);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("hostile run ids never leave the journal's folder, and its files are private", async () => {
  const dir = folder();
  try {
    const inside = join(dir, "journal");
    const journal = fileJournal(inside);
    const hostile = ["..", "../escape", "a/../../b", "/etc/passwd", ".", "a\\b", "%2e%2e", "x".repeat(256), "ünï", "a b"];
    for (const run of hostile) {
      await journal.append(run, 0, [entry(1, "WorkflowStarted")]);
      assert.deepEqual(await journal.read(run), [entry(1, "WorkflowStarted")], run);
    }
    assert.deepEqual(readdirSync(dir), ["journal"]);
    const files = readdirSync(inside);
    assert.equal(files.length, hostile.length);
    for (const name of files) {
      assert.match(name, /^[A-Za-z0-9_%~-]+\.jsonl$/);
      assert.ok(name.length < 255);
      assert.equal(statSync(join(inside, name)).mode & 0o777, 0o600, name);
    }
    assert.equal(statSync(inside).mode & 0o777, 0o700);
    assert.deepEqual((await journal.open()).sort(), [...hostile].sort());
    await assert.rejects(Promise.resolve().then(() => journal.read("")), /1 to 256 printable characters/);
    await assert.rejects(Promise.resolve().then(() => journal.read("a\nb")), /printable/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a torn last line left by a crash is ignored and replaced by the next append", async () => {
  const dir = folder();
  try {
    const journal = fileJournal(dir);
    await journal.append("torn", 0, [entry(1, "WorkflowStarted")]);
    const [name] = readdirSync(dir);
    appendFileSync(join(dir, name), '{"seq":2,"at":1,"ev');
    assert.deepEqual(await journal.read("torn"), [entry(1, "WorkflowStarted")]);
    await journal.append("torn", 1, [entry(2)]);
    assert.deepEqual(await fileJournal(dir).read("torn"), [entry(1, "WorkflowStarted"), entry(2)]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a damaged journal file, or one of another run, is refused with what to do", async () => {
  const dir = folder();
  try {
    const journal = fileJournal(dir);
    await journal.append("a", 0, [entry(1, "WorkflowStarted")]);
    writeFileSync(join(dir, "b.jsonl"), '{"betaflow-journal":1,"run":"a"}\n');
    await assert.rejects(Promise.resolve().then(() => journal.read("b")), /holds another run/);
    writeFileSync(join(dir, "c.jsonl"), '{"betaflow-journal":1,"run":"c"}\nnot json\n');
    await assert.rejects(Promise.resolve().then(() => journal.read("c")), /damaged at line 2/);
    writeFileSync(join(dir, "d.jsonl"), "{}\n");
    await assert.rejects(Promise.resolve().then(() => journal.read("d")), /is not a betaflow journal/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("an append another live process holds is a conflict, and a lock left by a dead one is taken over", async () => {
  const dir = folder();
  try {
    const journal = fileJournal(dir);
    await journal.append("held", 0, [entry(1, "WorkflowStarted")]);
    const [name] = readdirSync(dir);
    const lock = join(dir, `${name}.lock`);
    writeFileSync(lock, JSON.stringify({ host: hostname(), pid: 1 }));
    await assert.rejects(Promise.resolve().then(() => journal.append("held", 1, [entry(2)])), /being appended by process 1/);
    writeFileSync(lock, JSON.stringify({ host: hostname(), pid: 999999999 }));
    await journal.append("held", 1, [entry(2)]);
    assert.equal((await journal.read("held")).length, 2);
    writeFileSync(lock, "torn");
    await journal.append("held", 2, [entry(3)]);
    assert.equal((await journal.read("held")).length, 3);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a lock held from another host is never taken over, and the error says what to do", async () => {
  const dir = folder();
  try {
    const journal = fileJournal(dir);
    await journal.append("far", 0, [entry(1, "WorkflowStarted")]);
    const [name] = readdirSync(dir);
    const lock = join(dir, `${name}.lock`);
    writeFileSync(lock, JSON.stringify({ host: `not-${hostname()}`, pid: 999999999 }));
    await assert.rejects(Promise.resolve().then(() => journal.append("far", 1, [entry(2)])), /on the host not-.*delete .*\.lock/);
    assert.equal((await journal.read("far")).length, 1);
    assert.ok(readdirSync(dir).includes(`${name}.lock`));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the lock file names the host and the process holding it, and is gone once the append is done", () => {
  const dir = folder();
  try {
    const path = join(dir, "run.jsonl.lock");
    const held = locked(path, "run", () => JSON.parse(readFileSync(path, "utf8")) as unknown);
    assert.deepEqual(held, { host: hostname(), pid: process.pid });
    assert.deepEqual(readdirSync(dir), []);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
