import { chmodSync, closeSync, existsSync, fsyncSync, ftruncateSync, mkdirSync, openSync, readFileSync, readdirSync, writeSync } from "node:fs";
import { join } from "node:path";
import { FlowError, ConflictError } from "../errors";
import { ended } from "../outcomes";
import { isObject } from "../read";
import type { Entry, Journal } from "../types";
import { entries, expected, runId } from "./entries";
import { locked } from "./lock";
import { fileName } from "./names";
import { NAME } from "../../brand";

interface Held {
  run: string;
  entries: Entry[];
  whole: number;
}

const HEADER = `${NAME}-journal`;

function parsed(line: string, path: string, number: number): unknown {
  try {
    return JSON.parse(line);
  } catch {
    throw new FlowError(`the journal file ${path} is damaged at line ${number}; restore it from a backup`);
  }
}

function held(path: string): Held | null {
  if (!existsSync(path)) return null;
  const content = readFileSync(path, "utf8");
  const whole = content.lastIndexOf("\n") + 1;
  if (whole === 0) return null;
  const lines = content.slice(0, whole).split("\n").slice(0, -1);
  const header = parsed(lines[0] ?? "", path, 1);
  if (!isObject(header) || header[HEADER] !== 1 || typeof header.run !== "string") {
    throw new FlowError(`${path} is not a ${NAME} journal; move it out of the journal's folder`);
  }
  const read = lines.slice(1).map((line, at) => parsed(line, path, at + 2));
  return { run: header.run, entries: entries(read, `the journal file ${path}`), whole: new TextEncoder().encode(content.slice(0, whole)).length };
}

function synced(folder: string): void {
  const descriptor = openSync(folder, "r");
  try {
    fsyncSync(descriptor);
  } finally {
    closeSync(descriptor);
  }
}

function written(path: string, folder: string, run: string, kept: Held | null, lines: string): void {
  const fresh = kept === null;
  const descriptor = openSync(path, fresh ? "w" : "r+", 0o600);
  try {
    if (fresh) writeSync(descriptor, `${JSON.stringify({ [HEADER]: 1, run })}\n`);
    else ftruncateSync(descriptor, kept.whole);
    writeSync(descriptor, lines, fresh ? null : kept.whole);
    fsyncSync(descriptor);
  } finally {
    closeSync(descriptor);
  }
  if (fresh) synced(folder);
}

export function fileJournal(folder: string): Journal {
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  chmodSync(folder, 0o700);
  const path = (run: string) => join(folder, fileName(runId(run)));
  const owned = (run: string): Held | null => {
    const kept = held(path(run));
    if (kept !== null && kept.run !== run) throw new FlowError(`the journal file of ${run} holds another run; keep one folder per set of runs`);
    return kept;
  };
  return {
    read: (run) => owned(run)?.entries ?? [],
    append: (run, end, given) => {
      const target = path(run);
      const adding = entries(given, "the entries to append", expected(end));
      locked(`${target}.lock`, run, () => {
        const kept = owned(run);
        const length = kept?.entries.length ?? 0;
        if (length !== end) throw new ConflictError(`${run} ends at ${length}, not ${end}`);
        written(target, folder, run, kept, adding.map((entry) => `${JSON.stringify(entry)}\n`).join(""));
      });
    },
    open: () => {
      const files = readdirSync(folder)
        .filter((name) => name.endsWith(".jsonl"))
        .sort();
      const kept = files.map((name) => held(join(folder, name))).filter((found): found is Held => found !== null);
      return kept.filter((found) => !ended(found.entries)).map((found) => found.run);
    },
  };
}
