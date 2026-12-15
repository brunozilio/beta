import { closeSync, openSync, readFileSync, unlinkSync, writeSync } from "node:fs";
import { ConflictError } from "../errors";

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
    writeSync(descriptor, String(process.pid));
    closeSync(descriptor);
    return true;
  } catch (error) {
    if (code(error) !== "EEXIST") throw error;
    return false;
  }
}

function holder(path: string): number {
  try {
    return Number.parseInt(readFileSync(path, "utf8"), 10);
  } catch {
    return Number.NaN;
  }
}

export function locked<T>(path: string, run: string, work: () => T): T {
  if (!taken(path)) {
    const pid = holder(path);
    if (Number.isSafeInteger(pid) && pid > 0 && alive(pid)) {
      throw new ConflictError(`the journal of ${run} is being appended by process ${pid}`);
    }
    unlinkSync(path);
    if (!taken(path)) throw new ConflictError(`the journal of ${run} is being appended by another process`);
  }
  try {
    return work();
  } finally {
    unlinkSync(path);
  }
}
