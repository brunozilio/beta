import assert from "node:assert/strict";
import { test } from "node:test";
import { heldBy, owns, rightsOn } from "../page/rights.js";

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

test("whoever could act but for the owner is told whose the task is, until it is done", () => {
  const named = [{ id: "ana", name: "Ana" }, { id: "bia" }];
  const held = (card, me, may) => heldBy(card, { me, may, people: named });
  assert.equal(held(task("ana"), "bia", operator), "Ana");
  assert.equal(held(task("ana"), "bia", admin), "Ana");
  assert.equal(held(task("ana"), "ana", operator), "");
  assert.equal(held({ ...task("ana"), column: "done" }, "bia", operator), "");
  assert.equal(held(task("ana"), "bia", { approve: false, drive: false }), "");
  assert.equal(held(task(""), "bia", operator), "");
});
