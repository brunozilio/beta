/** OpenTelemetry GenAI spans, exported as OTLP JSON: part of the core. */
export interface Telemetry {
  endpoint: string;
  headers?: Record<string, string>;
  attributes?: Record<string, string>;
  /** Prompts, answers and tool arguments on the spans. Off sends names, models and usage only. */
  content?: boolean;
}

export type Attributes = Record<string, string | number | boolean>;

/**
 * A span of the trace. The core makes one per message, agent, model call and
 * tool call; a tool or a hook gets the one it runs under (`ctx.span`) and may
 * add to it or open spans of its own beneath it, which the core exports with
 * its own. Without telemetry every call does nothing.
 */
export interface Span {
  readonly traceId: string;
  readonly spanId: string;
  set(attributes: Attributes): void;
  event(name: string, attributes?: Attributes): void;
  /** Marks the span failed, with the error's text. */
  fail(message: string): void;
  /** A span beneath this one; end it when its work ends. */
  child(name: string, attributes?: Attributes): Span;
  end(): void;
}
