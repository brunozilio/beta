import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { around, language, many, speak, spoke, t } from "../page/words.js";

const PAGE = new URL("../page/", import.meta.url);
const ATTRIBUTES = /"?(?:title|placeholder|aria-label|aria-description|alt|note|label)"?:\s*"([^"]*)"/g;
const ASIDE = /toast\(\s*"|confirm\(\s*"|textContent\s*=\s*"[^"]/g;
const DRAWN = new Set(["Aa", "GitHub"]);
const CHILD = /h\("[^"]+",\s*\{[^{}]*\},\s*(?:[^()"]*[?:]\s*)?"([^"]*[A-Za-z]{2}[^"]*)"/g;

function spoken(words, work, code = "pt") {
  speak(code, words);
  try {
    work();
  } finally {
    speak("en", {});
  }
}

test("a text fills its holes in order, or where its translation puts them", () => {
  assert.equal(t("Use {}?", "git"), "Use git?");
  spoken({ "{} and {}": "{1} e {0}" }, () => assert.equal(t("{} and {}", "a", "b"), "b e a"));
});

test("what tells two meanings of a word apart is never shown", () => {
  assert.equal(t("Plan|verb"), "Plan");
  spoken({ "Plan|verb": "Planejar", Plan: "Plano" }, () => assert.deepEqual([t("Plan|verb"), t("Plan")], ["Planejar", "Plano"]));
});

test("a count takes the plural of the language it is said in", () => {
  assert.deepEqual([0, 1, 2].map((count) => many("{} file", "{} files", count)), ["0 files", "1 file", "2 files"]);
  spoken({ "{} file": "{} fichier", "{} files": "{} fichiers" }, () => assert.equal(many("{} file", "{} files", 0), "0 fichier"), "fr");
});

test("nodes go in the holes of a text as they are", () => {
  const node = { tag: "b" };
  assert.deepEqual(around("Ask {} now", node), ["Ask ", node, " now"]);
});

test("every request says which language the page speaks", () => {
  assert.equal(language(), "en");
  assert.deepEqual([spoke("/api/state"), spoke("/api/spaces?fresh=1")], ["/api/state?language=en", "/api/spaces?fresh=1&language=en"]);
});

test("the page shows no text of its own that is not translated", () => {
  const left = [];
  for (const file of readdirSync(PAGE).filter((name) => name.endsWith(".js"))) {
    const source = readFileSync(new URL(file, PAGE), "utf8");
    for (const [whole, words] of source.matchAll(ATTRIBUTES)) if (/[A-Za-z]{2}/.test(words)) left.push(`${file}: ${whole}`);
    for (const [whole] of source.matchAll(ASIDE)) left.push(`${file}: ${whole}`);
    for (const [, words] of source.matchAll(CHILD)) if (!DRAWN.has(words)) left.push(`${file}: ${words}`);
  }
  assert.deepEqual(left, []);
});
