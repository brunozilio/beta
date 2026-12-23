import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createStageModels, roleOf } from "../page/stagemodels.js";

const OPUS = "claude:claude-opus-5-6";
const now = (more = {}) => ({ models: [], model: OPUS, effort: "high", tiers: {}, shared: {}, base: { model: OPUS, effort: "high" }, ...more });

test("each stage names the model that leads it, its small one told beside it", () => {
  const chosen = now({ model: "claude:claude-sonnet-5-6", shared: { small: { model: "claude:claude-haiku-5-5" } }, tiers: { build_small: { model: "openai:gpt-6.3" } } });
  assert.deepEqual(roleOf("plan", chosen), { model: "claude:claude-sonnet-5-6", tip: "Main: Sonnet 5.6 High · Small: Haiku 5.5 Low" });
  assert.deepEqual(roleOf("build", chosen), { model: OPUS, tip: "Main: Opus 5.6 High · Small: gpt-6.3 Low" });
  assert.deepEqual(roleOf("build", now({ shared: { execute: { model: "openai:gpt-6.3", effort: "low" } } })), { model: "openai:gpt-6.3", tip: "Main: gpt-6.3 Low" });
});

test("a build with no default model names the one that planned", () => {
  const chosen = now({ base: { model: "", effort: "medium" } });
  assert.deepEqual(roleOf("build", chosen), { model: OPUS, tip: "Main: Opus 5.6 Medium" });
});

test("the review is read by its own model, and by nobody while none was chosen", () => {
  assert.deepEqual(roleOf("review", now()), { model: "", tip: "Review: No model" });
  assert.deepEqual(roleOf("review", now({ tiers: { review: { model: "openai:gpt-6.3" } } })), { model: "openai:gpt-6.3", tip: "Review: gpt-6.3 High" });
  assert.deepEqual(roleOf("review", now({ tiers: { review: { model: "off" } } })), { model: "", tip: "Review: No model" });
});

function opened(stage, held) {
  const body = fakeDom();
  const models = createStageModels({ now: () => held, may: () => true, choose: (fields) => Object.assign(held, fields) });
  const button = models.of(stage);
  body.append(button);
  button.click();
  const names = () => body.querySelectorAll(".grid-name").map((each) => each.textContent);
  const listed = () => body.querySelectorAll(".sel-row").map((each) => each.querySelector(".sel-label").textContent);
  return { body, button, models, names, listed };
}

test("the button beside a stage opens that stage's rows and no other", () => {
  assert.deepEqual(opened("plan", now()).names(), ["Main", "Small"]);
  assert.deepEqual(opened("build", now()).names(), ["Main", "Small"]);
  assert.deepEqual(opened("review", now()).names(), ["Review"]);
});

test("a choice for one stage leaves the other as it was", () => {
  const held = now({ models: [OPUS, "openai:gpt-6.3"] });
  const plan = opened("plan", held);
  plan.body.querySelectorAll(".grid-model")[0].click();
  plan.body.querySelectorAll(".sel-row").at(-1).click();
  assert.deepEqual([held.model, held.tiers], ["openai:gpt-6.3", {}]);
  assert.equal(roleOf("build", held).model, OPUS);
  const build = opened("build", held);
  build.body.querySelectorAll(".grid-model")[1].click();
  build.body.querySelectorAll(".sel-row").at(-1).click();
  assert.deepEqual(held.tiers, { build_small: { model: "openai:gpt-6.3" } });
  assert.equal(roleOf("plan", held).tip, "Main: gpt-6.3 High");
});

test("a review left to a person keeps a mark that opens the same menu", () => {
  const held = now({ models: [OPUS] });
  const { body, button, models, listed } = opened("review", held);
  body.querySelectorAll(".grid-model")[0].click();
  assert.deepEqual(listed(), ["Default", "No model", "Opus 5.6"]);
  body.querySelectorAll(".sel-row")[1].click();
  assert.deepEqual(held.tiers, { review: { model: "off" } });
  assert.equal(models.of("review"), button);
  assert.deepEqual([button.tagName, button.textContent, button.getAttribute("aria-label")], ["BUTTON", "", "Review: No model"]);
  assert.equal(button.children.length, 1);
  body.querySelectorAll(".grid-model")[0].click();
  body.querySelectorAll(".sel-row")[0].click();
  assert.deepEqual(held.tiers, {});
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
