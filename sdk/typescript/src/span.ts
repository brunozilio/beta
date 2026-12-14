import { randomBytes } from "node:crypto";
import type { Json, Span } from "./types";

type Attributes = Record<string, string | number | boolean>;

export type Sink = (span: Json) => void;

const hex = (bytes: number) => randomBytes(bytes).toString("hex");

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

export function recorded(sink: Sink, trace: string, parent: string, name: string, attributes: Attributes = {}): Span {
  const started = Date.now();
  const kept: Attributes = { ...attributes };
  const events: Json[] = [];
  let error: string | null = null;
  let ended = false;
  const span: Span = {
    traceId: trace,
    spanId: hex(8),
    set: (more) => void Object.assign(kept, more),
    event: (named, given = {}) => void events.push({ name: named, at_ms: Date.now(), attributes: given }),
    fail: (message) => {
      error = message;
    },
    child: (named, given) => recorded(sink, trace, span.spanId, named, given),
    end: () => {
      if (ended) return;
      ended = true;
      sink({ trace, id: span.spanId, parent, name, start_ms: started, end_ms: Date.now(), attributes: kept, events, error });
    },
  };
  return span;
}

export function beneath(sink: Sink, trace: string, id: string): Span {
  if (trace.length === 0) return quiet();
  return {
    traceId: trace,
    spanId: id,
    set: () => undefined,
    event: () => undefined,
    fail: () => undefined,
    child: (name, attributes) => recorded(sink, trace, id, name, attributes),
    end: () => undefined,
  };
}

export function root(sink: Sink, name: string, attributes?: Attributes): Span {
  return recorded(sink, hex(16), "", name, attributes);
}
