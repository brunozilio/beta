import { closeSync, openSync, readFileSync, unlinkSync, writeSync } from "node:fs";
import { hostname } from "node:os";
import { BetaflowError, ConflictError } from "../errors";

interface Holder {
  host: string;
  pid: number;
}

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

function taken(path: string): boolean {
  try {
    const descriptor = openSync(path, "wx", 0o600);
    try {
      writeSync(descriptor, JSON.stringify({ host: hostname(), pid: process.pid }));
    } finally {
      closeSync(descriptor);
    }
    return true;
  } catch (error) {
    if (code(error) !== "EEXIST") throw error;
    return false;
  }
}

function holder(path: string): Holder | null {
  try {
    const read: unknown = JSON.parse(readFileSync(path, "utf8"));
    const given = read as Partial<Holder>;
    if (typeof given.host !== "string" || typeof given.pid !== "number" || !Number.isSafeInteger(given.pid) || given.pid <= 0) return null;
    return { host: given.host, pid: given.pid };
  } catch {
    return null;
  }
}

function takeOver(path: string, run: string): void {
  const held = holder(path);
  if (held !== null && held.host !== hostname()) {
    throw new BetaflowError(
      `the journal of ${run} is locked by process ${held.pid} on the host ${held.host}, and a lock held from another host cannot be checked from here; keep one host per journal folder, or once that process is surely gone delete ${path}`,
    );
  }
  if (held !== null && alive(held.pid)) throw new ConflictError(`the journal of ${run} is being appended by process ${held.pid}`);
  unlinkSync(path);
  if (!taken(path)) throw new ConflictError(`the journal of ${run} is being appended by another process`);
}

export function locked<T>(path: string, run: string, work: () => T): T {
  if (!taken(path)) takeOver(path, run);
  try {
    return work();
  } finally {
    unlinkSync(path);
  }
}
