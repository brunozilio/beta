/**
 * The only ports the core reaches. The core keeps nothing: files, a database,
 * settings and sign-ins are the channel's, saved by its hooks (`MessagesAppended`,
 * `ConversationRewritten`, `PostModelCall`, `TurnEnd`, `SubagentStop`, `FolderAdded`,
 * `SettingsSaved`) and handed back with `SessionOptions` (`resume`, `config`).
 */
export interface Ports {
  http: Http;
  clock: Clock;
  random: Random;
}

export type Headers = [string, string][];

export interface Reply {
  status: number;
  body: string;
}

export interface Head {
  status: number;
  headers: Headers;
}

/** How the engine reaches the model providers and the telemetry endpoint. */
export interface Http {
  get(url: string, headers: Headers): Promise<Reply>;
  post(url: string, headers: Headers, body: string, seconds?: number): Promise<Reply>;
  stream(url: string, headers: Headers, body: string, chunk: (head: Head, bytes: Uint8Array) => boolean, seconds?: number): Promise<Head>;
}

export interface Clock {
  nowMs(): number;
  sleep(seconds: number): Promise<void>;
}

export interface Random {
  token(length: number): string;
  uuid(): string;
}
