import { join } from "node:path";
import { ConflictError, fileJournal } from "../../src/flow/index";
import { acquire } from "../../src/flow/journals/lock";
import { fileName } from "../../src/flow/journals/names";

const dir = process.env.APPENDER_DIR ?? "";
const run = process.env.APPENDER_RUN ?? "";
const label = process.env.APPENDER_LABEL ?? "";
const count = Number(process.env.APPENDER_COUNT ?? "0");
const deadline = Date.now() + 60_000;

function pause(): Promise<void> {
  return new Promise((done) => setTimeout(done, Math.floor(Math.random() * 3)));
}

async function crash(): Promise<void> {
  const lock = `${join(dir, fileName(run))}.lock`;
  while (Date.now() < deadline) {
    try {
      acquire(lock, run);
      process.kill(process.pid, "SIGKILL");
      return;
    } catch (error) {
      if (!(error instanceof ConflictError)) throw error;
      await pause();
    }
  }
  throw new Error(`${label} never took the lock`);
}

async function append(): Promise<void> {
  const journal = fileJournal(dir);
  let done = 0;
  while (done < count) {
    if (Date.now() > deadline) throw new Error(`${label} appended ${done} of ${count} before its deadline`);
    const end = (await journal.read(run)).length;
    try {
      await journal.append(run, end, [{ seq: end + 1, at: Date.now(), event: { type: "TimerFired", timer: `${label}-${done}` } }]);
      done += 1;
    } catch (error) {
      if (!(error instanceof ConflictError)) throw error;
      await pause();
    }
  }
}

void (count === 0 ? crash() : append());
