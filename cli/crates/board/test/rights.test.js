import assert from "node:assert/strict";
import { test } from "node:test";
import { owns, rightsOn } from "../page/rights.js";

const people = [{ id: "ana" }, { id: "bia" }];
const operator = { approve: true, drive: true, manage: false };
const admin = { ...operator, manage: true };
const task = (id) => ({ id: "c", owner: id ? { id } : null });
const acts = (card, me, may) => {
  const { drive, approve } = rightsOn(card, { me, may, people });
  return [drive, approve];
};

test("only who created a task acts on it, an administrator included", () => {
  assert.deepEqual(acts(task("ana"), "ana", operator), [true, true]);
  assert.deepEqual(acts(task("ana"), "bia", operator), [false, false]);
  assert.deepEqual(acts(task("ana"), "bia", admin), [false, false]);
  assert.equal(rightsOn(task("ana"), { me: "bia", may: admin, people }).manage, true);
});

test("a task of nobody is open to who may act, and one left behind to an administrator alone", () => {
  assert.deepEqual(acts(task(""), "bia", operator), [true, true]);
  assert.deepEqual(acts(undefined, "bia", operator), [true, true]);
  assert.deepEqual(acts(task("gone"), "bia", operator), [false, false]);
  assert.deepEqual(acts(task("gone"), "bia", admin), [true, true]);
  assert.equal(rightsOn(task("gone"), { me: "bia", may: admin, people: [] }).drive, false);
  assert.equal(owns(task("gone"), "bia"), false);
  assert.equal(owns(task(""), ""), false);
});
