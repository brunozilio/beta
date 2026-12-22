import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { steers, watchFocus } from "../../web/page/focus.js";

const PAGE = new URL("../page/", import.meta.url);
const sheets = readdirSync(PAGE).filter((name) => name.endsWith(".css")).map((name) => [name, readFileSync(new URL(name, PAGE), "utf8")]);
const styles = Object.fromEntries(sheets)["styles.css"];
const field = { closest: () => ({}) };
const button = { closest: () => null };

function told(type, given = {}) {
  return Object.assign(new Event(type, { cancelable: true }), given);
}

test("the page knows whether the person last moved by hand or by keyboard", () => {
  const page = new EventTarget();
  const root = { dataset: {} };
  watchFocus(page, root);
  assert.equal(root.dataset.by, undefined);
  page.dispatchEvent(told("pointerdown"));
  assert.equal(root.dataset.by, "hand");
  page.dispatchEvent(told("keydown", { key: "Escape" }));
  assert.equal(root.dataset.by, "hand");
  page.dispatchEvent(told("keydown", { key: "Tab" }));
  assert.equal(root.dataset.by, "keys");
  page.dispatchEvent(told("pointerdown"));
  assert.equal(root.dataset.by, "hand");
});

test("writing in a field is not moving by keyboard, leaving it with Tab is", () => {
  for (const key of ["a", "ArrowLeft", "Enter"]) assert.equal(steers({ key, target: field }), false, key);
  assert.equal(steers({ key: "Tab", target: field }), true);
  assert.equal(steers({ key: "Tab", target: field, defaultPrevented: true }), false);
  assert.equal(steers({ key: "ArrowDown", target: button }), true);
  assert.equal(steers({ key: "k", metaKey: true, target: button }), false);
});

test("every outline a focused control draws takes the one colour a click clears", () => {
  assert.match(styles, /:root\[data-by="hand"\] \{ --focus: transparent; \}/);
  for (const [name, text] of sheets) for (const rule of text.match(/^.*:focus-visible[^{]*\{[^}]*outline: [^;}]*solid[^}]*\}/gm) || []) assert.match(rule, /outline: 2px solid var\(--focus\)/, `${name}: ${rule}`);
});

test("a focused text field changes its background and never its border or its shadow", () => {
  const rules = sheets.flatMap(([name, text]) => (text.match(/^[^\n{]*:focus(?:-within)?(?![-\w])[^{]*\{[^}]*\}/gm) || []).map((rule) => `${name}: ${rule}`));
  assert.ok(rules.some((rule) => rule.includes(".input:not(button)") && rule.includes("background-color: var(--bg-selected)")));
  for (const rule of rules.filter((each) => !each.includes(".dock-thumb") && !each.includes(":not(:focus)"))) assert.doesNotMatch(rule, /border-color|box-shadow/);
});
