import assert from "node:assert/strict";
import { test } from "node:test";
import { allowedSaid, permissionInline, permissionMenu } from "../page/asking.js";
import { offerLine, offerOf } from "../page/trust.js";
import { fakeDom } from "./fakedom.js";

fakeDom();

const ask = (more = {}) => ({ kind: "ask", ask: "permission", status: "pending", tool: "Bash", input: { command: "npm install" }, always: "Bash(npm install)", reason: null, trusted: { action: "npm install", by: [{ id: "ana", times: 6 }] }, ...more });
const drives = { drive: true, approve: true };

test("only whoever accepted it often enough and may drive is offered the rule", () => {
  assert.deepEqual(offerOf(ask(), "ana", drives), { action: "npm install", times: 6 });
  assert.equal(offerOf(ask(), "bia", drives), null);
  assert.equal(offerOf(ask(), "", drives), null);
  assert.equal(offerOf(ask(), "ana", { approve: true }), null);
  assert.equal(offerOf(ask({ trusted: undefined }), "ana", drives), null);
  assert.equal(offerOf(ask({ reason: "the sensitive guardrail asks" }), "ana", drives), null);
  assert.equal(offerOf(ask({ always: null }), "ana", drives), null);
  assert.equal(offerOf(ask({ status: "answered" }), "ana", drives), null);
});

test("the offer comes after Accept and Dismiss, which stay as they were, and has no key", () => {
  const chosen = [];
  const choose = (id) => chosen.push(id);
  const offer = offerLine(offerOf(ask(), "ana", drives), { squad: "Payments", whole: true, busy: "", choose });
  const plain = permissionInline(ask(), "/w", { choose });
  const shown = permissionInline(ask(), "/w", { choose, offer });
  const drawn = (section) => section.querySelector(".actions").textContent;
  assert.equal(drawn(shown), drawn(plain));
  assert.equal(shown.children.at(-1), offer);
  assert.equal(offer.querySelector(".trust-said").textContent, "You accepted npm install 6 timesFor every task in Payments");
  assert.equal(offer.querySelectorAll("kbd").length, 0);
  offer.children.at(-1).click();
  assert.deepEqual(chosen, ["rule"]);
  assert.deepEqual(permissionMenu(ask()).map((each) => each.key), ["Y", "N", "A"]);
  assert.equal(allowedSaid(ask(), "rule"), "Always accepted");
});

test("an operator reads that the rule covers their own tasks", () => {
  const offer = offerLine({ action: "make check", times: 5 }, { squad: "Payments", whole: false, busy: "rule", choose() {} });
  assert.match(offer.querySelector(".trust-said").textContent, /Only for your tasks in Payments$/);
  assert.equal(offer.children.at(-1).getAttribute("disabled") !== null, true);
});
