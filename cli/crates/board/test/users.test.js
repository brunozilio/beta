import assert from "node:assert/strict";
import { test } from "node:test";
import { leaders, ROLES, roleName, signsOf, whyAccess, whyRole } from "../page/users.js";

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
