import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { hostname, tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileJournal } from "../../src/flow/index";
import { fileName } from "../../src/flow/journals/names";
import { NAME } from "../../src/brand";

const APPENDERS = 6;
const CRASHERS = 4;
const EACH = 25;

function child(dir: string, label: string, count: number): Promise<number | null> {
  const env = { ...process.env, APPENDER_DIR: dir, APPENDER_RUN: "order/7", APPENDER_LABEL: label, APPENDER_COUNT: String(count) };
  const started = spawn(process.execPath, [join(__dirname, "appender.js")], { env, stdio: ["ignore", "inherit", "inherit"] });
  return new Promise((done) => started.on("exit", done));
}

test("processes appending to one run through stale locks, some dying while they hold the lock, leave a journal with every entry once and no gap", async () => {
  const dir = mkdtempSync(join(tmpdir(), `${NAME}-takeover-`));
  try {
    const lock = `${join(dir, fileName("order/7"))}.lock`;
    mkdirSync(lock);
    writeFileSync(join(lock, "dead"), JSON.stringify({ host: hostname(), pid: 999999999, token: "dead" }));
    const appenders = Array.from({ length: APPENDERS }, (_, at) => child(dir, `appender${at}`, EACH));
    const crashers = Array.from({ length: CRASHERS }, (_, at) => child(dir, `crasher${at}`, 0));
    assert.deepEqual(
      await Promise.all(appenders),
      Array.from({ length: APPENDERS }, () => 0),
    );
    assert.deepEqual(
      await Promise.all(crashers),
      Array.from({ length: CRASHERS }, () => null),
    );
    const entries = await fileJournal(dir).read("order/7");
    assert.deepEqual(
      entries.map((entry) => entry.seq),
      Array.from({ length: APPENDERS * EACH }, (_, at) => at + 1),
    );
    const timers = entries.map((entry) => (entry.event as { timer: string }).timer);
    const expected = Array.from({ length: APPENDERS }, (_, who) => Array.from({ length: EACH }, (_, at) => `appender${who}-${at}`)).flat();
    assert.deepEqual([...timers].sort(), expected.sort());
    for (let who = 0; who < APPENDERS; who += 1) {
      const own = timers.filter((timer) => timer.startsWith(`appender${who}-`));
      assert.deepEqual(
        own,
        Array.from({ length: EACH }, (_, at) => `appender${who}-${at}`),
      );
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
