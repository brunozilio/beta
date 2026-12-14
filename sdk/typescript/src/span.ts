import type { Span } from "./types";

export function quiet(): Span {
  const span: Span = {
    traceId: "",
    spanId: "",
    set: () => undefined,
    event: () => undefined,
    fail: () => undefined,
    child: () => quiet(),
    end: () => undefined,
  };
  return span;
}
