export interface Span {
  readonly traceId: string;
  readonly spanId: string;
  set(attributes: Record<string, string | number | boolean>): void;
  event(name: string, attributes?: Record<string, string | number | boolean>): void;
  fail(message: string): void;
  child(name: string, attributes?: Record<string, string | number | boolean>): Span;
  end(): void;
}


export interface Telemetry {
  endpoint: string;
  headers?: Record<string, string>;
  attributes?: Record<string, string>;
}

