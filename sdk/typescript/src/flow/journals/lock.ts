import { randomBytes } from "node:crypto";
import { closeSync, mkdirSync, openSync, readFileSync, readdirSync, renameSync, rmdirSync, unlinkSync, writeSync } from "node:fs";
import { hostname } from "node:os";
import { join } from "node:path";
import { threadId } from "node:worker_threads";
import { FlowError, ConflictError } from "../errors";

export interface Disk {
  host: string;
  pid: number;
  thread: number;
  alive(pid: number): boolean;
  token(): string;
  mkdir(path: string): void;
  write(path: string, text: string): void;
  rename(from: string, to: string): void;
  list(path: string): string[];
  read(path: string): string;
  unlink(path: string): void;
  rmdir(path: string): void;
}

interface Holder {
  host: string;
  pid: number;
  thread: number;
}

const ROUNDS = 16;
const HELD = new Set(["ENOTEMPTY", "EEXIST"]);
const HOLDING = new Set<string>();

function code(error: unknown): string {
  return typeof error === "object" && error !== null ? String((error as { code?: unknown }).code ?? "") : "";
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return code(error) === "EPERM";
  }
}

export const system: Disk = {
  host: hostname(),
  pid: process.pid,
  thread: threadId,
  alive,
  token: () => randomBytes(16).toString("hex"),
  mkdir: (path) => mkdirSync(path, { mode: 0o700 }),
  write: (path, text) => {
    const descriptor = openSync(path, "wx", 0o600);
    try {
      writeSync(descriptor, text);
    } finally {
      closeSync(descriptor);
    }
  },
  rename: renameSync,
  list: readdirSync,
  read: (path) => readFileSync(path, "utf8"),
  unlink: unlinkSync,
  rmdir: rmdirSync,
};

function quietly(work: () => void, expected: Set<string>): void {
  try {
    work();
  } catch (error) {
    if (!expected.has(code(error))) throw error;
  }
}

function take(disk: Disk, path: string): string | null {
  const token = disk.token();
  const folder = `${path}.${token}`;
  disk.mkdir(folder);
  disk.write(join(folder, token), JSON.stringify({ host: disk.host, pid: disk.pid, thread: disk.thread, token }));
  try {
    disk.rename(folder, path);
    return token;
  } catch (error) {
    disk.unlink(join(folder, token));
    disk.rmdir(folder);
    if (HELD.has(code(error))) return null;
    if (code(error) === "ENOTDIR")
      throw new FlowError(`${path} is a file, not the lock folder this version keeps; once no process appends to this journal, delete it`);
    throw error;
  }
}

function holder(disk: Disk, path: string): Holder | null {
  try {
    const given = JSON.parse(disk.read(path)) as Partial<Holder>;
    if (typeof given.host !== "string" || typeof given.pid !== "number" || !Number.isSafeInteger(given.pid) || given.pid <= 0) return null;
    const thread = given.thread ?? 0;
    if (typeof thread !== "number" || !Number.isSafeInteger(thread) || thread < 0) return null;
    return { host: given.host, pid: given.pid, thread };
  } catch {
    return null;
  }
}

function owners(disk: Disk, path: string): string[] {
  try {
    return disk.list(path);
  } catch (error) {
    if (code(error) === "ENOENT") return [];
    throw error;
  }
}

function judged(disk: Disk, path: string, run: string): void {
  const names = owners(disk, path);
  if (names.length === 0) return;
  if (names.length > 1) throw new FlowError(`the lock folder ${path} of ${run} holds more than one owner; once no process appends to this journal, delete it`);
  const owner = join(path, names[0]);
  const held = holder(disk, owner);
  if (held !== null && held.host !== disk.host) {
    throw new FlowError(
      `the journal of ${run} is locked by process ${held.pid} on the host ${held.host}, and a lock held from another host cannot be checked from here; keep one host per journal folder, or once that process is surely gone delete ${path}`,
    );
  }
  const mine = held !== null && held.pid === disk.pid && held.thread === disk.thread;
  if (mine && HOLDING.has(owner)) throw new ConflictError(`the journal of ${run} is being appended by this process`);
  if (held !== null && !mine && disk.alive(held.pid)) throw new ConflictError(`the journal of ${run} is being appended by process ${held.pid}`);
  quietly(() => disk.unlink(owner), new Set(["ENOENT"]));
}

export function acquire(path: string, run: string, disk: Disk = system): string {
  for (let round = 0; round < ROUNDS; round += 1) {
    const token = take(disk, path);
    if (token !== null) {
      HOLDING.add(join(path, token));
      return token;
    }
    judged(disk, path, run);
  }
  throw new ConflictError(`the journal of ${run} is being appended by other processes that keep taking its lock; try the append again`);
}

export function release(path: string, token: string, disk: Disk = system): void {
  HOLDING.delete(join(path, token));
  disk.unlink(join(path, token));
  quietly(() => disk.rmdir(path), new Set(["ENOENT", ...HELD]));
}

export function locked<T>(path: string, run: string, work: () => T): T {
  const token = acquire(path, run);
  try {
    return work();
  } finally {
    release(path, token);
  }
}
