import { expect, test } from "bun:test";
import { placeOf } from "./snippet";

test("an edit is placed at the line its new text starts on, with the lines around it", () => {
  const content = ["a", "b", "c", "new one", "new two", "d", "e", "f", "g"].join("\n");
  expect(placeOf(content, "new one\nnew two")).toEqual({ start: 4, before: ["b", "c"], after: ["d", "e", "f"] });
});

test("an edit at the top of the file has nothing before it", () => {
  expect(placeOf("first\nsecond", "first")).toEqual({ start: 1, before: [], after: ["second"] });
});

test("text the file no longer holds is not placed", () => {
  expect(placeOf("a\nb", "zzz")).toBeNull();
});
