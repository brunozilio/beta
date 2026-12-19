import { expect, test } from "bun:test";
import { readdirSync } from "node:fs";
import { basename, resolve } from "node:path";
import { ASSETS } from "./assets";

test("every file of the page is embedded and served under its own name", () => {
  const files = readdirSync(resolve(import.meta.dir, "../public")).sort();
  expect(Object.keys(ASSETS).sort()).toEqual([...files.map((file) => `/${file}`), "/own/logo.png"].sort());
  for (const [path, file] of Object.entries(ASSETS)) expect(basename(file)).toBe(basename(path));
});
