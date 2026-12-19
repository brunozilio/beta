import type { Json } from "./types";

export class EngineError extends Error {
  constructor(
    message: string,
    readonly data?: Json,
  ) {
    super(message);
    this.name = "EngineError";
  }
}

export const PROTOCOL = 2;

export function said(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
