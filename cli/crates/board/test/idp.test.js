import assert from "node:assert/strict";
import { test } from "node:test";
import { bodyOf, changed, draftOf, keptAs, KINDS, kindName, placesOf } from "../page/idp.js";

const told = {
  kind: "oidc",
  issuer: "https://id.acme.com",
  client: "agents",
  scopes: "",
  groups: "",
  metadata: "",
  entity: "",
  secretFrom: "kept",
  secretName: "BETA_SSO_SECRET",
  roles: [{ group: "devs", role: "operator" }],
  everyone: "",
  hours: null,
  url: "https://agents.acme.com",
  places: { back: "https://agents.acme.com/api/sso/back", saml: "https://agents.acme.com/api/sso/saml", metadata: "https://agents.acme.com/api/sso/metadata", scim: "https://agents.acme.com/scim/v2" },
  directory: { on: false, tokenFrom: "", tokenName: null },
  restart: false,
};

test("the three ways the company signs in are offered, none first", () => {
  assert.deepEqual(KINDS, ["none", "oidc", "saml"]);
  assert.equal(kindName("oidc"), "Company account");
  assert.equal(kindName("none"), "Password or passkey");
});

test("what was saved is no change, and the secret is sent only when typed or removed", () => {
  const draft = draftOf(told);
  assert.equal(changed(draft, told), false);
  assert.equal("secret" in bodyOf(draft), false);
  draft.secret = "typed";
  assert.equal(bodyOf(draft).secret, "typed");
  assert.equal(changed(draft, told), true);
  draft.secret = null;
  assert.equal(bodyOf(draft).secret, null);
});

test("only the fields of the chosen way are sent, and empty role rows are left out", () => {
  const draft = draftOf(told);
  draft.roles.push({ group: "  ", role: "viewer" }, { group: " leads ", role: "admin" });
  draft.hours = "12";
  const body = bodyOf(draft);
  assert.deepEqual(body.roles, [
    { group: "devs", role: "operator" },
    { group: "leads", role: "admin" },
  ]);
  assert.equal(body.hours, 12);
  assert.equal("metadata" in body, false);
  draft.kind = "saml";
  draft.metadata = " /etc/idp.xml ";
  draft.secret = "never";
  const saml = bodyOf(draft);
  assert.equal(saml.metadata, "/etc/idp.xml");
  assert.equal("issuer" in saml, false);
  assert.equal("secret" in saml, false);
  draft.kind = "none";
  assert.deepEqual(bodyOf(draft), { kind: "none" });
});

test("the addresses the identity provider needs follow the way chosen", () => {
  assert.deepEqual(
    placesOf(told, "oidc").map((each) => each.value),
    ["https://agents.acme.com/api/sso/back"],
  );
  assert.deepEqual(
    placesOf(told, "saml").map((each) => each.value),
    ["https://agents.acme.com/api/sso/saml", "https://agents.acme.com/api/sso/metadata"],
  );
  assert.deepEqual(placesOf(told, "none"), []);
  assert.deepEqual(placesOf({ ...told, places: null }, "oidc"), []);
});

test("a secret is said to be kept or set by its variable, never shown", () => {
  assert.equal(keptAs("kept", "X"), "Kept on the server");
  assert.equal(keptAs("variable", "BETA_SSO_SECRET"), "Set by BETA_SSO_SECRET");
  assert.equal(keptAs("", null), "");
});
