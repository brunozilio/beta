import assert from "node:assert/strict";
import { test } from "node:test";
import { acceptSaid, added, changedPlan, draftOf, editsOf, emptied, MOST, moved } from "../page/planedit.js";

const plan = (id = "p1") => ({ id, kind: "plan", outline: { goal: "Refund a part.", steps: ["Add `amount`", "Check it", "Test it"], files: [] } });

test("a plan nobody touched is accepted as it is", () => {
  const doc = {};
  const draft = draftOf(doc, plan());
  assert.equal(changedPlan(draft), false);
  assert.equal(acceptSaid(draft), "Accept plan");
  assert.deepEqual(editsOf(draft), {});
  assert.deepEqual(editsOf(null), {});
});

test("a step left out, reworded, added or moved goes with the answer, and the acceptance says how many are left", () => {
  const draft = draftOf({}, plan());
  draft.rows[1].on = false;
  assert.equal(acceptSaid(draft), "Accept 2 steps");
  draft.rows[0].text = "Add  the\namount ";
  moved(draft, draft.rows[2], -2);
  added(draft).text = "Tell support";
  added(draft);
  assert.equal(acceptSaid(draft), "Accept 3 steps");
  assert.deepEqual(editsOf(draft), { plan: "p1", steps: [{ from: 2, text: "Test it" }, { from: 0, text: "Add the amount" }, { text: "Tell support" }] });
});

test("an edit made over other steps of the same plan is dropped, so it never lands on the wrong ones", () => {
  const doc = {};
  draftOf(doc, plan()).rows[0].on = false;
  const read = plan();
  read.outline.steps = ["Write it", "Test it"];
  const draft = draftOf(doc, read);
  assert.deepEqual(draft.rows.map((row) => row.text), ["Write it", "Test it"]);
  assert.deepEqual(editsOf(draft), {});
});

test("bringing everything back is no change, and a plan with no step left is not accepted", () => {
  const draft = draftOf({}, plan());
  for (const row of draft.rows) row.on = false;
  assert.equal(emptied(draft), true);
  assert.equal(acceptSaid(draft), "Accept plan");
  for (const row of draft.rows) row.on = true;
  assert.equal(emptied(draft), false);
  assert.equal(changedPlan(draft), false);
});

test("edits outlive a repaint and are dropped when a new plan arrives", () => {
  const doc = {};
  draftOf(doc, plan()).rows[0].text = "Mine";
  assert.equal(draftOf(doc, plan()).rows[0].text, "Mine");
  assert.equal(draftOf(doc, plan("p2")).rows[0].text, "Add `amount`");
});

test("a step does not leave the list and the list does not outgrow its limit", () => {
  const draft = draftOf({}, plan());
  assert.equal(moved(draft, draft.rows[0], -1), false);
  assert.equal(moved(draft, draft.rows[2], 1), false);
  while (added(draft));
  assert.equal(draft.rows.length, MOST);
});
