/** A span of the channel's own, exported with the engine's when it ends. */
export interface Span {
  /** Its trace's id. */
  readonly traceId: string;
  /** Its own id. */
  readonly spanId: string;
  /** Adds attributes, which keep their type. */
  set(attributes: Record<string, string | number | boolean>): void;
  /** Records an event at this moment. */
  event(name: string, attributes?: Record<string, string | number | boolean>): void;
  /** Marks the span failed with what went wrong. */
  fail(message: string): void;
  /** Opens a span beneath this one. */
  child(name: string, attributes?: Record<string, string | number | boolean>): Span;
  /** Ends the span and sends it to the engine; without telemetry it records nothing. */
  end(): void;
}


/** Where the engine posts OTLP/HTTP spans of every message, agent, model call and tool call. */
export interface Telemetry {
  /** The collector, `https://` or local; spans go to `<endpoint>/v1/traces`. */
  endpoint: string;
  /** Headers sent with every post, given as their values. */
  headers?: Record<string, string>;
  /** Resource attributes. */
  attributes?: Record<string, string>;
}
