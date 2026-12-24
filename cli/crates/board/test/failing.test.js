import assert from "node:assert/strict";
import { test } from "node:test";
import { failActs, failedLead } from "../page/failacts.js";
import { bared, failingOf, reportOf } from "../page/failing.js";
import { fakeDom } from "./fakedom.js";

fakeDom();
const error = (text) => ({ kind: "error", text });
const WHY = 'HTTP 400: {"detail":"Unsupported content type"}.';
const card = (...items) => ({ id: "c1", title: "README", model: "openai:gpt-6.3-astra", state: "failed", items });

test("the tries come counted from the server, and an error with no count is one", () => {
  assert.equal(failingOf({ ...card(error(WHY)), repeats: 4 }).times, 4);
  assert.equal(failingOf(card(error(WHY))).times, 1);
  assert.equal(failingOf(card()).times, 0);
});

test("a first error offers to try again or another model, and a repeated one another task too", () => {
  const ran = [];
  const acts = { retry: () => ran.push("retry"), choose: () => ran.push("choose"), investigate: () => ran.push("investigate"), stop: null };
  const names = (given) => failActs(given, acts).map((each) => each.textContent);
  const once = card(error(WHY));
  const twice = { ...card(error(WHY)), repeats: 2 };
  assert.deepEqual(names(once), ["Retry↵", "Choose another model"]);
  assert.deepEqual(names(twice), ["Investigate in another task", "Choose another model", "Retry↵"]);
  failActs(twice, acts).forEach((each) => each.click());
  assert.deepEqual(ran, ["investigate", "choose", "retry"]);
  assert.equal(failedLead(once), "Failed");
  assert.equal(failedLead(twice), "Same error 2 times");
});

test("the task that investigates carries the error, the model, the version, the task and the tries, and no secret", () => {
  const told = "refused key sk-ant-REDACTED with Bearer abcdefgh12345678 and token=hunter2secret";
  const { title, description } = reportOf({ ...card(error(told)), repeats: 2 }, { model: "openai:gpt-6.3-astra", version: "0.273.0" });
  assert.match(title, /^Investigate: refused key/);
  for (const part of ["README (c1)", "openai:gpt-6.3-astra", "0.273.0", "Attempts: 2"]) assert.ok(description.includes(part), part);
  for (const secret of ["abcdefghijkl", "abcdefgh12345678", "hunter2secret"]) assert.ok(!`${title}${description}`.includes(secret), secret);
  assert.equal(bared(WHY), WHY);
});
