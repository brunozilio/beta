import { existsSync } from "node:fs";
import { join } from "node:path";
import { VARIABLE } from "../../src/brand";
import { createEngine } from "../../src/flow/index";
import type { Engine, Worker, WorkerOptions } from "../../src/flow/types";

export const program = process.env[`${VARIABLE}_BINARY`] ?? join(__dirname, "..", "..", "..", "..", "..", "target", "debug", "engine");

export async function started(t: { skip(message?: string): void }): Promise<Engine | null> {
  if (!existsSync(program)) {
    t.skip(`build the engine first (cargo build -p stdio --bin engine) or set ${VARIABLE}_BINARY; ${program} is missing`);
    return null;
  }
  return createEngine({ binary: program });
}

export function later(ms: number): Promise<void> {
  return new Promise((done) => setTimeout(done, ms));
}

export function gate(): { opened: Promise<void>; open(): void } {
  let open = () => undefined as void;
  const opened = new Promise<void>((done) => {
    open = done;
  });
  return { opened, open };
}

export async function working(
  t: { skip(message?: string): void },
  options: WorkerOptions,
  work: (worker: Worker, engine: Engine) => Promise<void>,
): Promise<void> {
  const engine = await started(t);
  if (engine === null) return;
  try {
    await work(await engine.worker(options), engine);
  } finally {
    await engine.close();
  }
}
