import type { Json } from "./types";

export class BetaError extends Error {
  constructor(message: string, readonly data?: Json) {
    super(message);
    this.name = "BetaError";
  }
}

export const PROTOCOL = 2;

export function said(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
