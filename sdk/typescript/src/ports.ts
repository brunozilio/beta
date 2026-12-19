import { randomBytes, randomUUID } from "node:crypto";
import type { Clock, Head, Headers, Http, Ports, Random, Reply } from "./types";

function limit(seconds?: number): AbortSignal | undefined {
  return seconds === undefined ? undefined : AbortSignal.timeout(seconds * 1000);
}

function head(response: Response): Head {
  const headers: Headers = [];
  response.headers.forEach((value, name) => headers.push([name, value]));
  return { status: response.status, headers };
}

async function replied(response: Response): Promise<Reply> {
  return { status: response.status, body: await response.text() };
}

export const http: Http = {
  async get(url, headers) {
    return replied(await fetch(url, { headers }));
  },
  async post(url, headers, body, seconds) {
    return replied(await fetch(url, { method: "POST", headers, body, signal: limit(seconds) }));
  },
  async stream(url, headers, body, chunk, seconds) {
    const response = await fetch(url, { method: "POST", headers, body, signal: limit(seconds) });
    const opened = head(response);
    const reader = response.body?.getReader();
    while (reader !== undefined) {
      const read = await reader.read();
      if (read.done) break;
      if (!chunk(opened, read.value)) {
        await reader.cancel();
        break;
      }
    }
    return opened;
  },
};

export const clock: Clock = {
  nowMs: () => Date.now(),
  sleep: (seconds) => new Promise((done) => setTimeout(done, seconds * 1000)),
};

export const random: Random = {
  token: (length) =>
    randomBytes(Math.ceil(length / 2))
      .toString("hex")
      .slice(0, length),
  uuid: () => randomUUID(),
};

export const ports: Ports = { http, clock, random };
