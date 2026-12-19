import assert from "node:assert/strict";
import { test } from "node:test";
import { createProvider } from "../src/index";
import { ports } from "../src/ports";
import { Providers } from "../src/providers";
import type { Json, ProviderDefinition, Tokens } from "../src/types";

interface Seen {
  ends: boolean[];
  headers: [string, string][][];
  settings: Record<string, string>[];
}

function closing(seen: Seen): ProviderDefinition {
  return {
    info: { id: "closing", name: "Closing", label: "Closing", access: "key", window: 1000, framing: "ndjson" },
    settings: [
      ["api", "https://default.example"],
      ["max_output_tokens", "100"],
    ],
    base: (ctx) => ctx.settings.api ?? "",
    headers: () => [],
    encode: async (ctx) => {
      seen.settings.push(ctx.settings);
      return { call: { url: `${ctx.settings.api ?? ""}/turn`, headers: [], body: "{}" }, state: {} };
    },
    frame: (_state, frame, end) => {
      seen.ends.push(end);
      return frame.kind === "json" ? [{ type: "text", text: String(frame.value) }] : [];
    },
    end: () => [{ type: "done" }],
    classify: (status, body, headers) => {
      seen.headers.push(headers);
      const wait = headers.find(([name]) => name.toLowerCase() === "retry-after");
      return { kind: "overloaded", message: `${status} ${body}`, retry_after_ms: wait === undefined ? null : Number(wait[1]) * 1000 };
    },
    catalog: async () => [],
    session: {
      refresh: (ctx) => {
        seen.settings.push(ctx.settings);
        return null;
      },
      tokens: (ctx, answer) => {
        seen.settings.push(ctx.settings);
        return answer.previous as Tokens;
      },
    },
  };
}

function held(): { providers: Providers; seen: Seen } {
  const seen: Seen = { ends: [], headers: [], settings: [] };
  const credentials = { get: async () => null, put: async () => undefined };
  const definition = closing(seen);
  const providers = new Providers(ports);
  providers.add(createProvider(definition, { credentials, settings: { api: "https://first.example" } }));
  providers.add(createProvider(definition, { credentials, settings: { api: "https://second.example" } }));
  return { providers, seen };
}

function asked(call: Json, settings?: [string, string][]): Json {
  return { provider: "closing", call, ctx: { settings: settings ?? [], platform: { os: "linux", arch: "x64" } } };
}

const turn: Json = { config: null, turn: null };

test("a frame call tells the definition which frame is the last of a stream that closed", async () => {
  const { providers, seen } = held();
  const state = ((await providers.call("encode", asked(turn))) as { state: number }).state;
  const one = { type: "json", value: 1 };
  const two = { type: "json", value: 2 };
  await providers.call("frame", asked({ state, frames: [one, two], end: false }));
  await providers.call("frame", asked({ state, frames: [one, two], end: true }));
  assert.deepEqual(seen.ends, [false, false, false, true]);
});

test("a stream that closes with no frame left lets the definition say it is done", async () => {
  const { providers, seen } = held();
  const state = ((await providers.call("encode", asked(turn))) as { state: number }).state;
  assert.deepEqual(await providers.call("frame", asked({ state, frames: [], end: false })), []);
  assert.deepEqual(await providers.call("frame", asked({ state, frames: [], end: true })), [{ type: "done" }]);
  assert.deepEqual(seen.ends, []);
});

test("a refused answer is named with the headers the engine read", async () => {
  const { providers, seen } = held();
  const call = {
    status: 429,
    headers: [
      ["Retry-After", "7"],
      ["content-type", "text/plain"],
    ],
    body: "slow down",
  };
  const refusal = (await providers.call("classify", asked(call))) as { kind: string; retry_after_ms: number };
  assert.deepEqual(seen.headers, [
    [
      ["Retry-After", "7"],
      ["content-type", "text/plain"],
    ],
  ]);
  assert.equal(refusal.retry_after_ms, 7000);
  await providers.call("classify", asked({ status: 500, body: "" }));
  assert.deepEqual(seen.headers[1], []);
});

test("a request is built and a sign-in renewed with the settings of the session that asked, not the last instance's", async () => {
  const { providers, seen } = held();
  const first: [string, string][] = [
    ["api", "https://first.example"],
    ["max_output_tokens", "50"],
  ];
  const encoded = (await providers.call("encode", asked(turn, first))) as { url: string };
  assert.equal(encoded.url, "https://first.example/turn");
  await providers.call("session.refresh", asked({ previous: null }, first));
  await providers.call("session.tokens", asked({ status: 200, body: "{}", previous: null, now_ms: 1 }, first));
  const second = (await providers.call("encode", asked(turn, [["api", "https://second.example"]]))) as { url: string };
  assert.equal(second.url, "https://second.example/turn");
  assert.deepEqual(
    seen.settings.map((each) => each.api),
    ["https://first.example", "https://first.example", "https://first.example", "https://second.example"],
  );
  assert.equal(seen.settings[0].max_output_tokens, "50");
});
