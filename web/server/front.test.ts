import { describe, expect, test } from "bun:test";
import { parse } from "../public/diff.js";
import { markdown } from "../public/md.js";

describe("the page's readers", () => {
  test("a unified diff gives each line its old and new number", () => {
    const [file] = parse("diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -2,2 +2,2 @@ fn\n keep\n-old\n+new\n");
    expect(file.path).toBe("src/a.ts");
    expect(file.hunks[0].lines).toEqual([
      { kind: "ctx", old: 2, new: 2, text: "keep" },
      { kind: "del", old: 3, new: "", text: "old" },
      { kind: "add", old: "", new: 3, text: "new" },
    ]);
  });

  test("markdown escapes HTML the agent writes", () => {
    expect(markdown("<script>x</script> **b**")).toBe("<p>&lt;script&gt;x&lt;/script&gt; <strong>b</strong></p>");
  });

  test("markdown keeps numbered lists and inline code", () => {
    expect(markdown("1. **Model:** add `GiftCard`")).toBe("<ol><li><strong>Model:</strong> add <code>GiftCard</code></li></ol>");
  });
});
