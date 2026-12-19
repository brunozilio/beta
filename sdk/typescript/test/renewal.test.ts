import assert from "node:assert/strict";
import { test } from "node:test";
import { createProvider, defineAgent } from "../src/index";
import type { Config, ProviderDefinition, Tokens } from "../src/types";
import { scripted, script, started } from "./scripted";

const old: Tokens = {
  access_token: "old-token",
  refresh_token: "refresh-1",
  account_id: "acct",
  expires_at: null,
  email: null,
  subject: null,
  client: null,
};

function renewing(url: string): ProviderDefinition {
  const base = script(url);
  return {
    ...base,
    encode: async (_ctx, config, turn) => ({
      call: {
        url: `${url}/turn`,
        headers: [["content-type", "application/json"]],
        body: JSON.stringify({ model: turn.model, token: config.auth?.access_token ?? "" }),
      },
      state: {},
    }),
    classify: (status, body) => ({
      kind: status === 401 ? "unauthorized" : "provider",
      message: `the script answered ${status}: ${body}`,
      retry_after_ms: null,
    }),
    session: {
      refresh: (_ctx, previous) => ({
        url: `${url}/token`,
        content_type: "application/x-www-form-urlencoded",
        body: `grant_type=refresh_token&refresh_token=${previous.refresh_token}`,
        headers: [],
      }),
      tokens: (_ctx, answer) => {
        const given = JSON.parse(answer.body) as { access_token: string; refresh_token: string };
        return { ...(answer.previous ?? old), access_token: given.access_token, refresh_token: given.refresh_token };
      },
    },
  };
}

test("an expired sign-in is renewed through the definition and kept through the credentials", async (t) => {
  const engine = await started(t);
  if (engine === null) return;
  const server = await scripted();
  try {
    const kept: Config[] = [];
    const signedIn: Config = { api_key: "", base_url: "", method: "browser", auth: old };
    const provider = createProvider(renewing(server.url), {
      credentials: { get: async () => kept[kept.length - 1] ?? signedIn, put: async (config) => void kept.push(config) },
    });
    const agent = defineAgent({ name: "main", description: "Talks", instructions: "Talk.", model: provider("m1") });
    server.answer([{ error: "expired" }], 401);
    server.answer([{ access_token: "new-token", refresh_token: "refresh-2" }]);
    server.answer([{ text: "renewed" }, { done: true }]);
    const session = await engine.session({ root: "/work", agent });
    const outcome = await session.send("hello");
    assert.equal(outcome.text, "renewed", outcome.text);
    assert.ok(server.bodies[1].includes("refresh_token=refresh-1"), server.bodies[1]);
    assert.ok(server.bodies[2].includes("new-token"), server.bodies[2]);
    assert.equal(kept[0]?.auth?.access_token, "new-token");
    assert.equal(kept[0]?.auth?.refresh_token, "refresh-2");
    await session.close();
  } finally {
    server.close();
    await engine.close();
  }
});
