import { expect, test } from "bun:test";
import { listening } from "./listen";

const serve = (port: number) => Bun.serve({ hostname: "127.0.0.1", port, fetch: () => new Response("ok") });

test("a taken port gives way to a free one unless it was chosen", () => {
  const first = serve(0);
  const port = first.port ?? 0;
  const second = listening({ port, chosen: false }, serve);
  expect(second.port).not.toBe(port);
  expect(() => listening({ port, chosen: true }, serve)).toThrow();
  first.stop(true);
  second.stop(true);
});

test("any other failure is told", () => {
  expect(() =>
    listening({ port: 1, chosen: false }, () => {
      throw new Error("no");
    }),
  ).toThrow("no");
});
