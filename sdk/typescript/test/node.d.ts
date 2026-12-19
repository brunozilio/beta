declare const __dirname: string;

declare module "node:test" {
  interface TestContext {
    skip(message?: string): void;
  }
  export function test(name: string, run: (t: TestContext) => void | Promise<void>): void;
  export function after(run: () => void | Promise<void>): void;
}

declare module "node:assert/strict" {
  const assert: {
    equal(actual: unknown, expected: unknown, message?: string): void;
    notEqual(actual: unknown, expected: unknown, message?: string): void;
    deepEqual(actual: unknown, expected: unknown, message?: string): void;
    ok(value: unknown, message?: string): void;
    match(actual: string, expected: RegExp, message?: string): void;
    rejects(work: Promise<unknown> | (() => Promise<unknown>), expected?: RegExp): Promise<void>;
    throws(work: () => unknown, expected?: RegExp): void;
    fail(message?: string): never;
  };
  export default assert;
}

declare module "node:fs" {
  export function mkdtempSync(prefix: string): string;
  export function writeFileSync(path: string, text: string): void;
  export function appendFileSync(path: string, text: string): void;
  export function statSync(path: string): { mode: number };
  export function readdirSync(path: string): string[];
  export function rmSync(path: string, options?: { recursive?: boolean; force?: boolean }): void;
}

declare module "node:os" {
  export function tmpdir(): string;
  export function hostname(): string;
}

declare module "node:child_process" {
  export function execFileSync(file: string, args: string[], options?: { encoding?: "utf8"; cwd?: string }): string;
}

declare module "node:http" {
  interface Incoming {
    url?: string;
    on(event: "data", listener: (chunk: Uint8Array) => void): void;
    on(event: "end", listener: () => void): void;
  }
  interface Outgoing {
    writeHead(status: number, headers: Record<string, string>): void;
    end(body?: string): void;
  }
  interface Server {
    listen(port: number, host: string, ready: () => void): void;
    address(): { port: number } | string | null;
    close(): void;
  }
  export function createServer(handle: (request: Incoming, response: Outgoing) => void): Server;
}
