declare const process: {
  env: Record<string, string | undefined>;
  platform: string;
  arch: string;
  pid: number;
  execPath: string;
  kill(pid: number, signal?: number | string): boolean;
};

declare function require(name: string): unknown;
declare namespace require {
  function resolve(name: string): string;
}

declare module "node:child_process" {
  interface Readable {
    on(event: "data", listener: (chunk: Uint8Array) => void): void;
    on(event: "end" | "close", listener: () => void): void;
  }
  interface Writable {
    write(text: string): boolean;
    end(): void;
    on(event: "error", listener: (error: Error) => void): void;
  }
  export interface ChildProcess {
    stdin: Writable;
    stdout: Readable;
    pid: number | undefined;
    on(event: "exit", listener: (code: number | null) => void): void;
    on(event: "error", listener: (error: Error) => void): void;
    on(event: "spawn", listener: () => void): void;
    kill(signal?: string): boolean;
  }
  export function spawn(
    command: string,
    args: string[],
    options: { env?: Record<string, string | undefined>; stdio?: ("pipe" | "inherit" | "ignore")[] },
  ): ChildProcess;
}

declare module "node:crypto" {
  export function randomUUID(): string;
  export function randomBytes(size: number): { toString(encoding: "hex"): string };
  export function createHash(algorithm: "sha256"): {
    update(data: string): { digest(encoding: "hex"): string };
  };
}

declare module "node:fs" {
  export const constants: { X_OK: number };
  export function accessSync(path: string, mode: number): void;
  export function existsSync(path: string): boolean;
  export function mkdirSync(path: string, options?: { recursive?: boolean; mode?: number }): void;
  export function chmodSync(path: string, mode: number): void;
  export function openSync(path: string, flags: string, mode?: number): number;
  export function closeSync(descriptor: number): void;
  export function writeSync(descriptor: number, text: string, position?: number | null): number;
  export function fsyncSync(descriptor: number): void;
  export function ftruncateSync(descriptor: number, length: number): void;
  export function readFileSync(path: string, encoding: "utf8"): string;
  export function readdirSync(path: string): string[];
  export function unlinkSync(path: string): void;
  export function renameSync(from: string, to: string): void;
  export function rmdirSync(path: string): void;
}

declare module "node:path" {
  export const delimiter: string;
  export function join(...parts: string[]): string;
}

declare module "node:os" {
  export function hostname(): string;
}

declare module "node:worker_threads" {
  export const threadId: number;
}
