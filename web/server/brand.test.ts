import { expect, test } from "bun:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { brand } from "./config";

test("the name the program hands over comes first", () => {
  expect(brand({ PAGE_NAME: "acme" }, "/nowhere/brand.toml")).toBe("acme");
});

test("without it the name is read from the repository's brand file", () => {
  const file = join(mkdtempSync(join(tmpdir(), "board-brand-")), "brand.toml");
  writeFileSync(file, 'name = "demo"\ncoauthor = "Demo <demo@agent.invalid>"\n');
  expect(brand({}, file)).toBe("demo");
});

test("with neither the board refuses to guess a name", () => {
  expect(() => brand({}, "/nowhere/brand.toml")).toThrow("PAGE_NAME");
});
