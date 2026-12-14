declare const process: {
  env: Record<string, string | undefined>;
  platform: string;
  arch: string;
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
    on(event: "exit", listener: (code: number | null) => void): void;
    on(event: "error", listener: (error: Error) => void): void;
    kill(): boolean;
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
}

declare module "node:fs" {
  export const constants: { X_OK: number };
  export function accessSync(path: string, mode: number): void;
}

declare module "node:path" {
  export const delimiter: string;
  export function join(...parts: string[]): string;
}
