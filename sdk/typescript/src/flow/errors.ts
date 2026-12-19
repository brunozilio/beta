import { EngineError } from "../errors";
import type { Json } from "./types";

export class FlowError extends EngineError {
  constructor(message: string, data?: Json) {
    super(message, data);
    this.name = "FlowError";
  }
}

export class FatalError extends Error {
  constructor(
    message: string,
    readonly kind = "error",
  ) {
    super(message);
    this.name = "FatalError";
  }
}

export class ConflictError extends FlowError {
  constructor(message: string) {
    super(message, { kind: "conflict" });
    this.name = "ConflictError";
  }
}

export const PROTOCOL = 1;

export function said(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
