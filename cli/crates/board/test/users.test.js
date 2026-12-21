import assert from "node:assert/strict";
import { test } from "node:test";
import { cropOf, personOf, pictureOf, profileChanges, trackedNames } from "../page/avatar.js";
import { leaders, ROLES, roleName, shownName, signsOf, subOf, whyAccess, whyRole } from "../page/users.js";

const person = (id, fields = {}) => ({ id, name: id, from: "people", role: "viewer", active: true, signs: ["password"], passkeys: 0, you: false, ...fields });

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

test("nobody changes their own access, the owner's or that of someone the company signs in", () => {
  const people = [person("ana", { role: "admin" }), person("bia", { role: "admin" })];
  const me = person("bia", { role: "admin", you: true });
  assert.match(whyAccess(me, people), /yourself/);
  assert.match(whyRole(me, people), /your own/);
  const company = person("sso:1", { from: "sso", role: null, active: null, signs: ["sso"] });
  assert.match(whyRole(company, people), /company account/);
  assert.match(whyAccess(company, people), /company/);
  const owner = person("owner", { from: "owner", role: "owner", active: null, signs: [] });
  assert.match(whyRole(owner, people), /owner/);
  assert.match(whyAccess(owner, people), /owner/);
});

test("a deactivated person may always be reactivated", () => {
  const ana = person("ana", { role: "admin", active: false });
  assert.equal(whyAccess(ana, [ana, person("bia", { role: "admin" })]), "");
});

test("how a person signs in names each way they have", () => {
  assert.equal(signsOf(person("ana", { passkeys: 2 })), "Password · 2 passkeys");
  assert.equal(signsOf(person("ana", { passkeys: 1 })), "Password · 1 passkey");
  assert.equal(signsOf(person("sso:1", { signs: ["sso"] })), "Company account");
  assert.equal(signsOf(person("owner", { from: "owner", signs: [] })), "This computer's key");
});

test("a person is drawn by the name they chose, with the name they sign in with beside it", () => {
  const ana = person("ana", { shown: "Ana Lima" });
  assert.equal(shownName(ana), "Ana Lima");
  assert.equal(subOf(ana), "ana · Password");
  assert.equal(shownName(person("bia")), "bia");
  assert.equal(subOf(person("bia")), "Password");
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

test("the names issues gave that match nobody are offered once, in order", () => {
  const cards = [{ assignee: { id: "", name: "Marina" } }, { assignee: { id: "", name: "marina " } }, { assignee: { id: "ana", name: "ana" } }, { assignee: null }, { assignee: { id: "", name: "Bruno" } }, { assignee: { id: "", name: "Marina" } }];
  assert.deepEqual(trackedNames(cards), ["Bruno", "Marina", "marina"]);
});

test("saving the account sends only what changed", () => {
  const saved = { display: "Ana", picture: "data:image/png;base64,OLD", email: "ana@example.com" };
  assert.deepEqual(profileChanges(saved, { ...saved }), []);
  assert.deepEqual(profileChanges(saved, { ...saved, display: " Ana L " }), [["PUT", "/api/profile", { name: "Ana L" }]]);
  assert.deepEqual(profileChanges(saved, { ...saved, picture: "data:image/webp;base64,NEW" }), [["PUT", "/api/profile/photo", { photo: "NEW" }]]);
  assert.deepEqual(profileChanges(saved, { ...saved, picture: "" }), [["DELETE", "/api/profile/photo"]]);
  assert.deepEqual(profileChanges(saved, { ...saved, email: " ana@acme.dev " }), [["PUT", "/api/profile/email", { email: "ana@acme.dev" }]]);
  assert.deepEqual(profileChanges(saved, { ...saved, email: "" }), [["PUT", "/api/profile/email", { email: "" }]]);
});
