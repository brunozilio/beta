export type Headers = [string, string][];


export interface Reply {
  status: number;
  body: string;
}


export interface Head {
  status: number;
  headers: Headers;
}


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


export interface Ports {
  http: Http;
  clock: Clock;
  random: Random;
}

