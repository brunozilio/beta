/** Header names and values, in order. */
export type Headers = [string, string][];


/** A whole HTTP answer. */
export interface Reply {
  /** The HTTP status. */
  status: number;
  /** The body. */
  body: string;
}


/** The head of a streamed HTTP answer. */
export interface Head {
  /** The HTTP status. */
  status: number;
  /** The headers. */
  headers: Headers;
}


/** The HTTP a provider definition uses for its own work, such as `catalog`; the engine does the HTTP of every turn itself. */
export interface Http {
  /** Gets `url`. */
  get(url: string, headers: Headers): Promise<Reply>;
  /** Posts `body`, giving up after `seconds` when given. */
  post(url: string, headers: Headers, body: string, seconds?: number): Promise<Reply>;
  /** Posts `body` and hands each chunk of the answer to `chunk`, which returns false to stop. */
  stream(url: string, headers: Headers, body: string, chunk: (head: Head, bytes: Uint8Array) => boolean, seconds?: number): Promise<Head>;
}


/** The time. */
export interface Clock {
  /** Milliseconds since the epoch. */
  nowMs(): number;
  /** Waits `seconds`. */
  sleep(seconds: number): Promise<void>;
}


/** Random values. */
export interface Random {
  /** A random text of `length` letters and digits. */
  token(length: number): string;
  /** A random UUID. */
  uuid(): string;
}


/** The ports the SDK lends provider definitions; Node's `fetch`, clock and random by default. */
export interface Ports {
  /** The HTTP. */
  http: Http;
  /** The time. */
  clock: Clock;
  /** Random values. */
  random: Random;
}
