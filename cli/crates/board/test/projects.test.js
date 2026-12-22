import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { toggleMenu } from "../page/menu.js";
import { KEPT, changed, cloneOf, moved, optionsOf, valueOf } from "../page/squads.js";
import { element, fakeDom, press } from "./fakedom.js";

const fields = [...KEPT, "issues"];

test("a repository cloned from the code host is named by its owner and name", () => {
  assert.equal(cloneOf("/home/srv/.beta/repos/server/acme/shop"), "acme/shop");
  assert.equal(cloneOf("/home/srv/.beta/repos/ana/acme/shop"), "acme/shop");
  assert.equal(cloneOf("/home/srv/code/shop"), "");
  assert.equal(cloneOf(""), "");
});

test("a squad saved before members existed reads as having none", () => {
  assert.deepEqual(valueOf({ name: "Shop" }, "members"), []);
  assert.equal(valueOf({ name: "Shop" }, "issues"), "");
  assert.equal(valueOf(null, "name"), "");
});

test("a squad is changed only when one of its fields differs from what is saved", () => {
  const saved = { name: "Shop", folders: ["/a"], members: ["ana"], context: "", issues: "SHOP", repos: [{ name: "a" }] };
  const draft = Object.fromEntries(fields.map((field) => [field, valueOf(saved, field)]));
  assert.equal(changed(draft, saved, fields), false);
  assert.equal(changed({ ...draft, members: ["ana", "bia"] }, saved, fields), true);
  assert.equal(changed({ ...draft, issues: "" }, saved, fields), true);
  assert.equal(changed({ ...draft, folders: [] }, saved, fields), true);
  assert.equal(changed(Object.fromEntries(fields.map((field) => [field, valueOf(null, field)])), null, fields), false);
});

test("a space kept on a squad but no longer listed is still offered by its key", () => {
  const source = { field: "issues", spaces: [{ key: "SHOP", name: "Shop" }] };
  assert.deepEqual(optionsOf(source, "SHOP"), [{ key: "SHOP", name: "Shop" }]);
  assert.deepEqual(optionsOf(source, "OLD").map((each) => each.key), ["OLD", "SHOP"]);
  assert.deepEqual(optionsOf({ spaces: null }, ""), []);
});

test("j and k move through the squads and stop at the new squad row and at the first", () => {
  const ids = ["a", "b", ""];
  assert.equal(moved(ids, "a", 1), "b");
  assert.equal(moved(ids, "b", 1), "");
  assert.equal(moved(ids, "", 1), "");
  assert.equal(moved(ids, "a", -1), "a");
  assert.equal(moved(ids, "", -1), "b");
});

test("a menu that keeps stays open while picking, keeps what was typed and ticks what was picked", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  let held = [];
  const left = [];
  const groups = () => [
    { items: ["ana", "bia"].map((name) => ({ label: name, on: held.includes(name), run: () => (held = held.includes(name) ? held.filter((one) => one !== name) : [...held, name]) })) },
    { items: [{ label: "elsewhere", leaves: true, run: () => left.push("elsewhere") }] },
  ];
  toggleMenu({ anchor, label: "People", search: true, keep: true, groups });
  const input = () => body.querySelector(".sel-input");
  input().value = "bi";
  input().dispatchEvent(new Event("input"));
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(held, ["bia"]);
  assert.equal(body.querySelectorAll(".sel").length, 1);
  assert.equal(input().value, "bi");
  assert.equal(body.querySelectorAll(".sel-tick").length, 1);
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(held, []);
  assert.equal(body.querySelectorAll(".sel-tick").length, 0);
  input().value = "else";
  input().dispatchEvent(new Event("input"));
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(left, ["elsewhere"]);
  assert.equal(body.querySelectorAll(".sel").length, 0);
});

test("the context of a squad is plain text, saved as typed", () => {
  const page = readFileSync(new URL("../page/projects.js", import.meta.url), "utf8");
  assert.match(page, /textarea\.input\.sq-area/);
  assert.doesNotMatch(page, /contenteditable|createEditor/);
});

test("the squads screen renders the tracker fields the server lists and names none itself", () => {
  const page = readFileSync(new URL("../page/projects.js", import.meta.url), "utf8");
  assert.doesNotMatch(page, /jira|confluence|zephyr/i);
  assert.match(page, /source\.field/);
});

test("a button drawn as a field takes the field's focus border from the keyboard only", () => {
  const styles = readFileSync(new URL("../page/styles.css", import.meta.url), "utf8");
  const focused = [...styles.matchAll(/^\s*([^{}\n]*\.input[^{}\n]*:focus[^{}\n]*) \{ border-color: var\(--ring-focus\)/gm)].map(([, selector]) => selector);
  assert.deepEqual(focused, [".input:not(button):focus, button.input:focus-visible"]);
});
