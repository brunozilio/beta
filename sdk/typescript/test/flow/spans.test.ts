import assert from "node:assert/strict";
import { test } from "node:test";
import { Peer } from "../../src/peer";
import { spanned } from "../../src/flow/spans";
import type { Json } from "../../src/flow/types";

function filing(traced: boolean, sent: string[]) {
  const peer = new Peer({ write: (line) => void sent.push(line), handle: async () => null, notified: () => undefined });
  return { peer, within: 1, traced, run: "r", workflow: "w", version: 1 };
}

test("span attributes JSON cannot hold are refused before the work runs, so the work never runs twice", async () => {
  for (const traced of [true, false]) {
    const sent: string[] = [];
    let ran = 0;
    const attributes = { amount: BigInt(5) } as unknown as Record<string, Json>;
    await assert.rejects(
      spanned(filing(traced, sent), "charge", attributes, () => {
        ran += 1;
        return "charged";
      }),
      /the span's attributes is not a value JSON can hold/,
    );
    assert.equal(ran, 0);
    assert.deepEqual(sent, []);
  }
});
