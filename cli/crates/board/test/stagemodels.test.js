import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createStageModels, roleOf } from "../page/stagemodels.js";

const now = (more = {}) => ({ models: [], model: "claude:claude-opus-5-6", effort: "high", tiers: {}, shared: {}, ...more });

test("a stage names the model that really leads it, and the one its helpers were given only beside it", () => {
  assert.deepEqual(roleOf("plan", now()), { model: "claude:claude-opus-5-6", beside: "", tip: "Main: Opus 5.6 High" });
  assert.deepEqual(roleOf("build", now()), { model: "claude:claude-opus-5-6", beside: "", tip: "Main: Opus 5.6 High" });
  const same = roleOf("build", now({ tiers: { execute: { model: "claude:claude-sonnet-5-6" } } }));
  assert.deepEqual([same.model, same.beside, same.tip], ["claude:claude-opus-5-6", "", "Main: Opus 5.6 High · Execute: Sonnet 5.6 High"]);
  const other = roleOf("build", now({ shared: { execute: { model: "openai:gpt-6.3", effort: "low" } } }));
  assert.deepEqual([other.beside, other.tip], ["openai:gpt-6.3", "Main: Opus 5.6 High · Execute: gpt-6.3 Low"]);
});

test("the review is read by its own model, and by the main one while none was chosen", () => {
  assert.equal(roleOf("review", now()).model, "claude:claude-opus-5-6");
  assert.deepEqual(roleOf("review", now({ tiers: { review: { model: "openai:gpt-6.3" } } })), { model: "openai:gpt-6.3", beside: "", tip: "Review: gpt-6.3 High" });
});

test("whoever drives gets a button, anyone else plain words, and only the three stages that use a model have one", () => {
  fakeDom();
  let drives = true;
  let held = now();
  const models = createStageModels({ now: () => held, may: () => drives, choose: () => {} });
  assert.deepEqual(["brief", "shipped"].map(models.of), [null, null]);
  const plan = models.of("plan");
  assert.deepEqual([plan.tagName, plan.textContent, plan.getAttribute("aria-label")], ["BUTTON", "Opus 5.6", "Main: Opus 5.6 High"]);
  held = now({ model: "claude:claude-sonnet-5-6" });
  assert.equal(models.of("plan"), plan);
  assert.equal(plan.textContent, "Sonnet 5.6");
  const key = models.key();
  drives = false;
  assert.notEqual(models.key(), key);
  assert.deepEqual([models.of("plan").tagName, models.of("plan").textContent], ["SPAN", "Sonnet 5.6"]);
});
