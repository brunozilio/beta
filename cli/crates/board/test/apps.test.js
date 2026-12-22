import assert from "node:assert/strict";
import { test } from "node:test";
import { element, fakeDom } from "./fakedom.js";

const body = fakeDom();
const { accessOf, commandFor, mountApps } = await import("../page/apps.js");
const { brand } = await import("../page/brand.js");
brand.name = "beta";
const link = { id: "l1", name: "Claude", scopes: "see work", squad: "s1", at: 0 };
const squads = [{ id: "s1", name: "Payments" }];

test("a connected app says its squad and what it can access", () => {
  assert.equal(accessOf(link, squads), "Payments · View tasks · Work on tasks");
  assert.equal(accessOf({ ...link, squad: "" }, squads), "View tasks · Work on tasks");
});

test("the command for Claude Code carries the address", () => {
  assert.match(commandFor("https://a.test/mcp"), /^claude mcp add --transport http \S+ https:\/\/a\.test\/mcp$/);
});

test("a person disconnects an app from its row", async () => {
  const root = element("main");
  body.append(root);
  const sent = [];
  const said = [];
  const ask = async (method, path, given) => {
    sent.push([method, path, given]);
    return { address: "https://a.test/mcp", links: method === "GET" ? [link] : [] };
  };
  mountApps(root, { ask, toast: (text) => said.push(text), known: { squads: () => squads }, back() {} });
  await new Promise((done) => setImmediate(done));
  const button = root.querySelectorAll(".btn").find((each) => each.textContent === "Disconnect");
  button.dispatchEvent(new Event("click"));
  await new Promise((done) => setImmediate(done));
  assert.deepEqual(sent[1], ["POST", "/api/oauth/unlink", { id: "l1" }]);
  assert.deepEqual(said, ["Claude disconnected"]);
  assert.equal(root.querySelectorAll(".set-item").length, 0);
});
