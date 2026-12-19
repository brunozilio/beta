import { randomBytes } from "node:crypto";
import { said } from "./errors";
import type { Peer } from "../peer";
import { json } from "./read";
import type { Json } from "./types";

export interface Filing {
  peer: Peer;
  within: number;
  traced: boolean;
  run: string;
  workflow: string;
  version: number;
}

export async function spanned<T>(filing: Filing, name: string, attributes: Record<string, Json>, work: () => T | Promise<T>): Promise<T> {
  const kept = json(attributes ?? {}, "the span's attributes");
  if (!filing.traced) return await work();
  const start = Date.now();
  let error: string | null = null;
  try {
    return await work();
  } catch (failed) {
    error = said(failed);
    throw failed;
  } finally {
    const span = {
      trace: "",
      id: randomBytes(8).toString("hex"),
      parent: "",
      run: filing.run,
      workflow: filing.workflow,
      version: filing.version,
      work: { type: "custom", name: String(name), attributes: kept },
      marks: [],
      start_ms: start,
      end_ms: Math.max(start, Date.now()),
      error,
    };
    await filing.peer.request("telemetry.span", { span }, filing.within).catch(() => undefined);
  }
}
