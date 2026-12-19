/** Where the engine posts OTLP/HTTP spans and metrics of every run call and step attempt. */
export interface Telemetry {
  /** The collector, `https://` or a loopback `http://`; spans go to `<endpoint>/v1/traces`, metrics to `<endpoint>/v1/metrics`. */
  endpoint: string;
  /** Headers sent with every post, given as their values. */
  headers?: Record<string, string>;
  /** Resource attributes. */
  attributes?: Record<string, string>;
}

/** A circuit breaker's state. */
export interface Tally {
  /** Failures in a row. */
  failures: number;
  /** When it opened, in ms since 1970, or null while closed. */
  opened: number | null;
}

/** Where breakers' tallies are kept, when the channel keeps them; the engine keeps them in memory otherwise. */
export interface Breakers {
  /** The tally of a key; `{ failures: 0, opened: null }` for one never seen. */
  get(key: string): Tally | Promise<Tally>;
  /** Saves the tally of a key. */
  put(key: string, tally: Tally): void | Promise<void>;
}
