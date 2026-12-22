import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { parse } from "../page/patch.js";
import { detailsOf, whenOf } from "../page/figures.js";
import { repeated, tallyOf } from "../page/folding.js";
import { brandName, brandOf } from "../page/logos.js";
import { markdown } from "../page/md.js";
import { byProvider, modelChoices, modelLabel } from "../page/models.js";
import { crumbs, toggled } from "../page/paths.js";
import { dataOf, fitted } from "../page/pictures.js";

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

test("a link whose address holds another address stays one anchor with only its own attributes", () => {
  const html = markdown("[a](https://x.example/(https://y.example/style=position:fixed;inset:0;x:)");
  assert.equal(html.match(/<a /g).length, 1);
  const tags = html.match(/<a [^>]*>/g);
  assert.deepEqual(tags, ['<a href="https://x.example/(https://y.example/style=position:fixed;inset:0;x:" target="_blank" rel="noreferrer">']);
});

test("markdown links and bare addresses both become anchors", () => {
  assert.equal(
    markdown("see [docs](https://d.example/a) and https://e.example/b (https://f.example/c)"),
    '<p>see <a href="https://d.example/a" target="_blank" rel="noreferrer">docs</a> and <a href="https://e.example/b" target="_blank" rel="noreferrer">https://e.example/b</a> (<a href="https://f.example/c" target="_blank" rel="noreferrer">https://f.example/c</a>)</p>',
  );
});

test("markdown keeps numbered lists and inline code", () => {
  assert.equal(markdown("1. **Model:** add `GiftCard`"), "<ol><li><strong>Model:</strong> add <code>GiftCard</code></li></ol>");
});

test("a model is named by its family and version, and by its id when the name is not enough", () => {
  assert.equal(modelLabel("claude:claude-opus-5-5"), "Opus 5.5");
  assert.equal(modelLabel("claude:claude-sonnet-4-20250514"), "Sonnet 4");
  assert.equal(modelLabel("compatible:llama3:8b"), "llama3:8b");
  const rows = modelChoices(["a:claude-opus-5-5", "a:claude-opus-5-5-fast", "b:gpt-6"]);
  assert.deepEqual(rows.map((row) => [row.value, row.title]), [
    ["a:claude-opus-5-5", "claude-opus-5-5"],
    ["a:claude-opus-5-5-fast", "claude-opus-5-5-fast"],
    ["b:gpt-6", "gpt-6"],
  ]);
});

test("the models are listed under their provider, named once however many it has", () => {
  const groups = byProvider(modelChoices(["claude:claude-opus-5-5", "openai:gpt-6", "claude:claude-sonnet-5", "compatible:llama3:8b"]));
  assert.deepEqual(groups.map((group) => [group.name, group.rows.map((row) => row.title)]), [
    ["Claude", ["Opus 5.5", "Sonnet 5"]],
    ["ChatGPT", ["gpt-6"]],
    ["OpenAI-compatible API", ["llama3:8b"]],
  ]);
  assert.deepEqual(byProvider([]), []);
});

test("every provider of the program but the one with no brand has its name and logo", () => {
  const folder = new URL("../../../../core/crates/providers/src/", import.meta.url);
  const sources = readdirSync(folder, { recursive: true }).filter((each) => /^[a-z]+\/mod\.rs$/.test(each)).map((each) => readFileSync(new URL(each, folder), "utf8"));
  const ids = sources.map((text) => text.match(/pub const ID: &str = "([^"]+)"/)?.[1]).filter((id) => id && id !== "compatible");
  assert.ok(ids.length > 0);
  for (const id of ids) assert.notEqual(brandName(id), id);
  assert.equal(brandName("constructor"), "constructor");
  assert.equal(brandName(brandOf("claude:claude-opus-5-5")), "Claude");
});

test("an answer is shown once, with what it cost, though the usage line comes between its text and its result", () => {
  const items = [
    { kind: "text", text: "Done.\n" },
    { kind: "console", text: "2s · 10 in · 3 out" },
    { kind: "result", text: "Done." },
  ];
  assert.ok(repeated(items, 0));
  assert.equal(tallyOf(items, 2), "2s · 10 in · 3 out");
  assert.equal(tallyOf([{ kind: "console", text: "Model set" }, items[2]], 1), "");
  assert.ok(!repeated([{ kind: "text", text: "First" }, items[2]], 0));
});

test("the page names no tracker, so any of them may bring its issues", () => {
  const folder = new URL("../page/", import.meta.url);
  const shown = readdirSync(folder).filter((name) => name.endsWith(".js"));
  for (const name of shown) assert.doesNotMatch(readFileSync(new URL(name, folder), "utf8"), /Jira/, name);
});

test("a chosen folder takes the place of the ones inside it and leaves when chosen again", () => {
  assert.deepEqual(toggled(["/w/api", "/work"], "/w"), ["/work", "/w"]);
  assert.deepEqual(toggled(["/work", "/w"], "/w"), ["/work"]);
  assert.deepEqual(crumbs("/w/api"), [
    { name: "/", path: "/" },
    { name: "w", path: "/w" },
    { name: "api", path: "/w/api" },
  ]);
});

test("an audited act shows what it was about and leaves out what has a column of its own", () => {
  const line = { at: "2026-12-20T00:00:00Z", id: "a", name: "Ana", did: "run", role: "admin", via: "web", session: "s", command: "/model", task: "t1" };
  assert.equal(detailsOf(line), "/model · task: t1");
  assert.equal(whenOf("not a date"), "not a date");
});

test("a large image is made smaller in its own shape, and a small one stays", () => {
  assert.deepEqual(fitted(4000, 1000), [2000, 500]);
  assert.deepEqual(fitted(640, 480), [640, 480]);
  assert.deepEqual(fitted(1, 9000), [1, 2000]);
  assert.equal(dataOf("data:image/png;base64,b25l"), "b25l");
});
