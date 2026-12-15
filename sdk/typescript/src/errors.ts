import type { Json } from "./types";

export class BetaflowError extends Error {
  constructor(message: string, readonly data?: Json) {
    super(message);
    this.name = "BetaflowError";
  }
}

export class FatalError extends Error {
  constructor(message: string, readonly kind = "error") {
    super(message);
    this.name = "FatalError";
  }
}

export class ConflictError extends BetaflowError {
  constructor(message: string) {
    super(message, { kind: "conflict" });
    this.name = "ConflictError";
  }
}

export const PROTOCOL = 1;

export function said(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
