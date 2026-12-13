export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/** One line of the wire, in either direction. The same envelope plugins speak today (`crates/plugin/PROTOCOL.md`). */
export type Line = Request | Answer | Notification;

export interface Request {
  id: number;
  method: string;
  params?: Json;
  /** The id of the other side's request this one is made while answering. */
  within?: number;
}

export type Answer =
  | { id: number; result: Json }
  | { id: number; error: { message: string; data?: Json } };

export interface Notification {
  method: string;
  params?: Json;
}

/** How the SDK reaches the engine. */
export type Transport =
  /** Spawns the `beta` binary shipped in the npm package and speaks over its stdin and stdout. */
  | { kind: "stdio"; binary?: string; home?: string; env?: Record<string, string> }
  /** Reaches a running daemon on this machine or the network (a phone, a remote desktop). */
  | { kind: "websocket"; url: string; key: string };

export const PROTOCOL = 1;

/** First exchange, like `describe` for plugins. */
export interface Hello {
  protocol: typeof PROTOCOL;
  client: { name: string; version: string };
  /** What the client can draw; the engine falls back to plain questions for what it cannot. */
  /**
   * The hook events this side has hooks for. The engine sends only these over
   * the wire, so an event nobody listens to (a piece of the stream) costs nothing.
   */
  listens: string[];
  can: {
    review: boolean;
    reviewPages: boolean;
    forms: boolean;
    pictures: boolean;
    editor: boolean;
  };
}

export interface Welcome {
  protocol: typeof PROTOCOL;
  engine: { name: string; version: string; build: string };
  home: string;
  /** Problems found at start: broken skills, plugins that failed, settings keys ignored. */
  problems: string[];
}

/** Every error the engine sends says what to do next, as `Result<T, String>` does in Rust. */
export class BetaError extends Error {
  constructor(message: string, readonly data?: Json) {
    super(message);
  }
}
