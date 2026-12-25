import assert from "node:assert/strict";
import { test } from "node:test";
import { cropOf, personOf, pictureOf } from "../page/avatar.js";
import { ROLES, roleName } from "../page/people.js";
import { leaders, menuOf, shownName, whyAccess, whyRole } from "../page/users.js";

const person = (id, fields = {}) => ({ id, name: id, from: "people", role: "viewer", active: true, signs: ["password"], you: false, ...fields });

test("only the four roles a person may be given are offered, the highest first", () => {
  assert.deepEqual(ROLES, ["admin", "operator", "approver", "viewer"]);
  assert.equal(roleName("admin"), "Administrator");
  assert.equal(roleName(null), "From company groups");
});

test("the last active administrator can be neither demoted nor deactivated, and a second one frees both", () => {
  const ana = person("ana", { role: "admin" });
  const people = [ana, person("bia"), person("cid", { role: "admin", active: false })];
  assert.deepEqual(leaders(people), [ana]);
  assert.match(whyRole(ana, people), /last administrator/);
  assert.match(whyAccess(ana, people), /last administrator/);
  const two = [ana, person("bia", { role: "admin" })];
  assert.equal(whyRole(ana, two), "");
  assert.equal(whyAccess(ana, two), "");
});

test("nobody changes their own access or the owner's, and the company gives the role of whoever it signs in", () => {
  const people = [person("ana", { role: "admin" }), person("bia", { role: "admin" })];
  const me = person("bia", { role: "admin", you: true });
  assert.match(whyAccess(me, people), /yourself/);
  assert.match(whyRole(me, people), /your own/);
  const company = person("sso:1", { from: "sso", role: null, active: null, signs: ["sso"] });
  assert.match(whyRole(company, people), /company account/);
  assert.equal(whyAccess(company, people), "");
  const owner = person("owner", { from: "owner", role: "owner", active: null, signs: [] });
  assert.match(whyRole(owner, people), /owner/);
  assert.match(whyAccess(owner, people), /owner/);
});

test("a deactivated person may always be reactivated", () => {
  const ana = person("ana", { role: "admin", active: false });
  assert.equal(whyAccess(ana, [ana, person("bia", { role: "admin" })]), "");
});

test("a person is drawn by the name they chose, else by the name they sign in with", () => {
  assert.equal(shownName(person("ana", { shown: "Ana Lima" })), "Ana Lima");
  assert.equal(shownName(person("bia")), "bia");
});

test("a face takes the current name and photo of the person it draws, else what the card kept", () => {
  const people = [{ id: "ana", name: "Ana Lima", photo: "p1.png" }];
  assert.deepEqual(personOf({ id: "ana", name: "ana" }, people), { id: "ana", name: "Ana Lima", photo: "p1.png" });
  assert.deepEqual(personOf({ id: "cid", name: "cid" }, people), { id: "cid", name: "cid", photo: "" });
  assert.deepEqual(personOf({ id: "", name: "Marina" }, people), { id: "", name: "Marina", photo: "" });
});

test("a photo is fetched once for each version and never when there is none", async () => {
  let asked = 0;
  const read = async () => (asked++, "data:image/png;base64,AA");
  assert.equal(await pictureOf("ana", "", read), "");
  assert.equal(await pictureOf("ana", "v1.png", read), "data:image/png;base64,AA");
  assert.equal(await pictureOf("ana", "v1.png", read), "data:image/png;base64,AA");
  assert.equal(asked, 1);
  assert.equal(await pictureOf("bia", "v1.png", async () => "javascript:alert(1)"), "");
});

test("a photo is cut to the square in its middle", () => {
  assert.deepEqual(cropOf(400, 200), { x: 100, y: 0, side: 200 });
  assert.deepEqual(cropOf(100, 300), { x: 0, y: 100, side: 100 });
});

const offers = (person, people, change = () => {}, remove = () => {}) => menuOf(person, people, change, remove).flatMap((group) => group.items);
const labels = (person, people) => offers(person, people).map((item) => item.label);

test("a row's menu gives the four roles the block and the delete, and a company account no role", () => {
  const people = [person("ana", { role: "admin" }), person("bia")];
  assert.deepEqual(labels(people[1], people), ["Administrator", "Operator", "Approver", "Viewer", "Block access", "Delete user"]);
  assert.deepEqual(labels(person("sso:1", { from: "sso", role: null }), people), ["Block access", "Delete user"]);
  assert.deepEqual(labels(person("sso:1", { from: "sso", role: null, active: false }), people), ["Unblock access", "Delete user"]);
});

test("there is no menu for you, the owner and the last administrator", () => {
  const ana = person("ana", { role: "admin" });
  assert.deepEqual(menuOf(ana, [ana]), []);
  assert.deepEqual(menuOf(person("sso:1", { from: "sso", you: true }), [ana]), []);
  assert.deepEqual(menuOf(person("owner", { from: "owner", role: "owner" }), [ana]), []);
});

test("blocking and deleting ask once more, and unblocking does not", () => {
  const asked = [];
  const people = [person("ana", { role: "admin" })];
  const change = (wanted) => asked.push(wanted);
  const [block, remove] = offers(person("sso:1", { from: "sso", role: null }), people, change, () => asked.push("delete"));
  const [restore] = offers(person("sso:1", { from: "sso", role: null, active: false }), people, change);
  assert.deepEqual([block.sure, remove.sure, restore.sure], ["Confirm", "Confirm", undefined]);
  block.run();
  remove.run();
  restore.run();
  assert.deepEqual(asked, [{ active: false }, "delete", { active: true }]);
});
