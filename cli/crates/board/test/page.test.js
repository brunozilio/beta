import assert from "node:assert/strict";
import { test } from "node:test";
import { parse } from "../page/diff.js";
import { markdown } from "../page/md.js";

test("a unified diff gives each line its old and new number", () => {
  const [file] = parse("diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -2,2 +2,2 @@ fn\n keep\n-old\n+new\n");
  assert.equal(file.path, "src/a.ts");
  assert.deepEqual(file.hunks[0].lines, [
    { kind: "ctx", old: 2, new: 2, text: "keep" },
    { kind: "del", old: 3, new: "", text: "old" },
    { kind: "add", old: "", new: 3, text: "new" },
  ]);
});

test("markdown escapes HTML the agent writes", () => {
  assert.equal(markdown("<script>x</script> **b**"), "<p>&lt;script&gt;x&lt;/script&gt; <strong>b</strong></p>");
});

test("markdown keeps numbered lists and inline code", () => {
  assert.equal(markdown("1. **Model:** add `GiftCard`"), "<ol><li><strong>Model:</strong> add <code>GiftCard</code></li></ol>");
});
