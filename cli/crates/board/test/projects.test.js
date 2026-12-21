import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { KEPT, changed, cloneOf, optionsOf, strangers, valueOf } from "../page/squads.js";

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

test("only the people not yet in the squad are offered", () => {
  const people = [{ id: "ana", name: "Ana" }, { id: "bia", name: "Bia" }];
  assert.deepEqual(strangers(people, ["ana"]), [{ id: "bia", name: "Bia" }]);
  assert.deepEqual(strangers(people, []), people);
});

test("the squads screen renders the tracker fields the server lists and names none itself", () => {
  const page = readFileSync(new URL("../page/projects.js", import.meta.url), "utf8");
  assert.doesNotMatch(page, /jira|confluence|zephyr/i);
  assert.match(page, /source\.field/);
});
